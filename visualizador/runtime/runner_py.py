# Runner do lado Python. O visualizador troca as marcas __VT_*__ e executa com
# python3. Uma lista do Python guarda ponteiros, então o rastreador em C não
# serve aqui: na animação o sort recebe um Vetor, uma lista que anota cada
# leitura e escrita. Na medida de tempo ele recebe uma lista comum.
#
#   python3 runner.py check
#   python3 runner.py trace <n> <seed> <padrao> <timeout_s>
#   python3 runner.py bench <seed> <padrao> <reps> <timeout_s> <n1> [n2 ...]

import gc
import signal
import sys
import time
import traceback
from array import array
from collections.abc import MutableSequence

ARQUIVO = "__VT_SORT_PATH__"
MAX_EVENTOS = 4_000_000

saida = sys.stdout


class TempoEsgotado(BaseException):
    pass


class Vetor(MutableSequence, list):
    """Lista que anota os acessos. O que não está aqui (append, pop, remove,
    reverse, in...) vem de MutableSequence e passa pelos métodos abaixo."""

    pos = array("q")  # índice * 2 + (1 se escrita)
    val = array("q")
    truncado = False

    def _anota(self, escrita, i, x):
        if len(Vetor.pos) >= MAX_EVENTOS:
            Vetor.truncado = True
        elif isinstance(x, int):
            Vetor.pos.append(i * 2 + escrita)
            Vetor.val.append(x)

    def _indices(self, k):
        return range(*k.indices(len(self)))

    def __len__(self):
        return list.__len__(self)

    def __getitem__(self, k):
        x = list.__getitem__(self, k)
        if isinstance(k, slice):
            for i, y in zip(self._indices(k), x):
                self._anota(0, i, y)
        else:
            k = k.__index__()
            self._anota(0, k if k >= 0 else k + len(self), x)
        return x

    def __setitem__(self, k, x):
        if isinstance(k, slice):
            x = list(x)
            ini = self._indices(k)
            antes = len(self)
            list.__setitem__(self, k, x)
            # se o tamanho mudou, tudo depois da fatia andou de lugar
            mudou = range(ini.start, len(self)) if len(self) != antes else ini
            for i in mudou:
                self._anota(1, i, list.__getitem__(self, i))
        else:
            list.__setitem__(self, k, x)
            k = k.__index__()
            self._anota(1, k if k >= 0 else k + len(self), x)

    def __delitem__(self, k):
        if isinstance(k, slice):
            apagados = self._indices(k)
            ini = min(apagados, default=len(self))
        else:
            k = k.__index__()
            ini = k if k >= 0 else k + len(self)
        list.__delitem__(self, k)
        self._deslocou(ini)

    def insert(self, k, x):
        ini = slice(k, None).indices(len(self))[0]
        list.insert(self, k, x)
        self._deslocou(ini)

    def _deslocou(self, ini):
        for i in range(ini, len(self)):
            self._anota(1, i, list.__getitem__(self, i))

    def __iter__(self):
        i = 0
        while i < len(self):
            yield self[i]
            i += 1

    def __reversed__(self):
        for i in range(len(self) - 1, -1, -1):
            yield self[i]

    def index(self, x, ini=0, fim=sys.maxsize):
        for i in range(*slice(ini, fim).indices(len(self))):
            if self[i] == x:
                return i
        raise ValueError(f"{x!r} is not in list")

    def clear(self):
        del self[:]

    def copy(self):
        return self[:]

    def sort(self, **kw):
        self[:] = sorted(self, **kw)

    def __add__(self, outro):
        return self[:] + list(outro)

    def __radd__(self, outro):
        return list(outro) + self[:]


def gerar(n, seed, padrao):
    """Mesma sequência de vt_generate() em vt_trace.c."""
    rng = seed & 0xFFFFFFFF or 0x9E3779B9

    def sorteio():
        nonlocal rng
        rng ^= (rng << 13) & 0xFFFFFFFF
        rng ^= rng >> 17
        rng ^= (rng << 5) & 0xFFFFFFFF
        return rng

    v = list(range(1, n + 1))
    if padrao == 0:
        for i in range(n - 1, 0, -1):
            j = sorteio() % (i + 1)
            v[i], v[j] = v[j], v[i]
    elif padrao == 2:
        v.reverse()
    elif padrao == 3:
        for _ in range(max(n // 10, 1)):
            i = sorteio() % n
            j = sorteio() % n
            v[i], v[j] = v[j], v[i]
    elif padrao == 4:
        v = [1 + sorteio() % 5 * max(n // 5, 1) for _ in range(n)]
    return v


def escrever(texto):
    saida.write(texto)
    saida.flush()


def descrever(e):
    """A mensagem do erro com a linha do arquivo do sort onde ele aconteceu."""
    if isinstance(e, SyntaxError):
        return f"{type(e).__name__}: {e.msg} (linha {e.lineno})"
    linhas = [q.lineno for q in traceback.extract_tb(e.__traceback__) if q.filename == ARQUIVO]
    onde = f" (linha {linhas[-1]})" if linhas else ""
    return " ".join(f"{type(e).__name__}: {e}{onde}".split())


def compilar():
    with open(ARQUIVO, encoding="utf-8") as f:
        return compile(f.read(), ARQUIVO, "exec")


def carregar():
    # __name__ diferente de "__main__": os testes do arquivo não rodam aqui
    escopo = {"__name__": "vt_sort", "__file__": ARQUIVO}
    exec(compilar(), escopo)
    exec("def __vt_entry(v, n):\n    return __VT_CALL__\n", escopo)
    return escopo["__vt_entry"]


def resultado(v, r):
    """O vetor final: o próprio v ou, se o sort devolveu outra lista, ela."""
    v = list.copy(v)
    if isinstance(r, (list, tuple)) and v != sorted(v):
        return list(r)
    return v


def rastrear(n, seed, padrao, timeout_s):
    inicial = gerar(n, seed, padrao)
    escrever("INIT " + " ".join(map(str, inicial)) + "\n")
    v = Vetor()
    list.extend(v, inicial)
    r, problema = None, None
    signal.alarm(timeout_s)
    try:
        entrada = carregar()
        r = entrada(v, n)
    except TempoEsgotado:
        problema = "CRASH TIMEOUT"
    except (Exception, SystemExit) as e:
        problema = "ERRO " + descrever(e)
    signal.alarm(0)

    partes = [f"{'W' if p & 1 else 'R'} {p >> 1} {x}\n" for p, x in zip(Vetor.pos, Vetor.val)]
    saida.write("".join(partes))
    if Vetor.truncado:
        saida.write("TRUNC\n")
    final = resultado(v, r)
    if problema:
        saida.write(problema + "\n")
    if all(isinstance(x, int) for x in final):
        saida.write("FINAL " + " ".join(map(str, final)) + "\n")
    saida.write(f"SORTED {int(final == sorted(inicial))}\n")
    escrever("END\n")


def medir(seed, padrao, reps, timeout_s, tamanhos):
    signal.alarm(timeout_s)
    try:
        entrada = carregar()
        gc.disable()  # como o timeit: a coleta de lixo sujaria os tempos
        for n in tamanhos:
            inicial = gerar(n, seed, padrao)
            certo = sorted(inicial)
            entrada(inicial.copy(), n)  # aquecimento
            tempos, ok = [], True
            for _ in range(reps):
                v = inicial.copy()
                t = time.perf_counter_ns()
                r = entrada(v, n)
                tempos.append(time.perf_counter_ns() - t)
                ok = ok and resultado(v, r) == certo
            tempos.sort()
            escrever(f"BENCH {n} {tempos[reps // 2]} {tempos[0]} {int(ok)}\n")
    except TempoEsgotado:
        escrever("CRASH TIMEOUT\n")
    except (Exception, SystemExit) as e:
        escrever("ERRO " + descrever(e) + "\n")
    signal.alarm(0)
    escrever("END\n")


def estourou(*_):
    raise TempoEsgotado


def main():
    modo, *resto = sys.argv[1:] or [""]
    if modo == "check":
        try:
            compilar()
        except (SyntaxError, ValueError) as e:
            sys.exit("".join(traceback.format_exception_only(e)))
        return
    nums = [int(x) for x in resto]
    signal.signal(signal.SIGALRM, estourou)
    sys.stdout = sys.stderr  # um print() no sort não pode se misturar ao rastro
    if modo == "trace" and len(nums) == 4:
        rastrear(*nums)
    elif modo == "bench" and len(nums) >= 5:
        medir(*nums[:4], nums[4:])
    else:
        sys.exit("uso: check | trace <n> <seed> <padrao> <timeout> | bench <seed> <padrao> <reps> <timeout> <n...>")


main()
