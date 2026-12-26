// Lê um arquivo de sort (C, Rust, Python ou Blood) e descobre qual função chamar e como.
// Nada aqui altera o arquivo: só leitura.

use regex::Regex;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Lang {
    C,
    Rust,
    Python,
    Blood,
}

impl Lang {
    pub const TODAS: [Lang; 4] = [Lang::C, Lang::Rust, Lang::Python, Lang::Blood];

    pub fn nome(self) -> &'static str {
        match self {
            Lang::C => "C",
            Lang::Rust => "Rust",
            Lang::Python => "Python",
            Lang::Blood => "Blood",
        }
    }
    pub fn pasta(self) -> &'static str {
        match self {
            Lang::C => "C",
            Lang::Rust => "Rust",
            Lang::Python => "Python",
            Lang::Blood => "Blood",
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            Lang::C => "c",
            Lang::Rust => "rs",
            Lang::Python => "py",
            Lang::Blood => "blood",
        }
    }
}

/// Como o vetor é passado: `(v, n)` ou `(v, inicio, fim)`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Forma {
    SoVetor,
    VetorTamanho,
    VetorIntervalo,
    /// Rust: `fn f(v: &[T]) -> Vec<T>`; Blood: `fn f(v: [T]) -> Vec<T>` (devolve um vetor novo)
    DevolveNovo,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Assinatura {
    pub funcao: String,
    pub tipo_elem: String,
    pub forma: Forma,
    /// Blood não converte inteiros sozinho: o tipo de cada parâmetro depois do vetor
    pub tipos_indice: Vec<String>,
    /// a linha da assinatura como aparece no arquivo, para mostrar na tela
    pub texto: String,
}

#[derive(Clone, Debug)]
pub enum Deteccao {
    NaoExiste,
    Vazio,
    Ok(Assinatura),
    Erro(String),
}

impl Assinatura {
    /// Chamada usada dentro do runner. `fim_inclusivo` só vale para (v, inicio, fim).
    pub fn chamada(&self, lang: Lang, fim_inclusivo: bool) -> String {
        let f = &self.funcao;
        let fim = if fim_inclusivo { "n - 1" } else { "n" };
        // no Blood o tamanho é u64; outro tipo precisa de n.to_i32() etc.
        let conv = |i: usize, x: &str| match self.tipos_indice.get(i).map(String::as_str) {
            None | Some("u64") => x.to_string(),
            Some(t) if x == "n" => format!("n.to_{t}()"),
            Some(t) => format!("({x}).to_{t}()"),
        };
        match (lang, &self.forma) {
            (Lang::C, Forma::VetorTamanho) => format!("{f}(v, n)"),
            (Lang::C, Forma::VetorIntervalo) => format!("{f}(v, 0, {fim})"),
            (Lang::C, _) => format!("{f}(v)"),
            (Lang::Rust, Forma::SoVetor) => format!("{f}(v)"),
            (Lang::Rust, Forma::VetorTamanho) => format!("{f}(v, n as _)"),
            (Lang::Rust, Forma::VetorIntervalo) => format!("{f}(v, 0 as _, ({fim}) as _)"),
            (Lang::Rust, Forma::DevolveNovo) => format!("{{ let r = {f}(v); *v = r.into_iter().collect(); }}"),
            (Lang::Python, Forma::VetorTamanho) => format!("{f}(v, n)"),
            (Lang::Python, Forma::VetorIntervalo) => format!("{f}(v, 0, {fim})"),
            (Lang::Python, _) => format!("{f}(v)"),
            (Lang::Blood, Forma::SoVetor) => format!("{f}(mut v)"),
            (Lang::Blood, Forma::VetorTamanho) => format!("{f}(mut v, {})", conv(0, "n")),
            (Lang::Blood, Forma::VetorIntervalo) => format!("{f}(mut v, 0, {})", conv(1, fim)),
            (Lang::Blood, Forma::DevolveNovo) => format!("vt_copiar(mut novo, {f}(v))"),
        }
    }
}

pub fn normalizar(nome: &str) -> String {
    nome.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Tira comentários `//` e `/* */`, respeitando strings e chars.
fn sem_comentarios(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == '/' && i + 1 < b.len() && b[i + 1] == '/' {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && i + 1 < b.len() && b[i + 1] == '*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                if b[i] == '\n' {
                    out.push('\n');
                }
                i += 1;
            }
            i += 2;
        } else if c == '"' {
            out.push(c);
            i += 1;
            while i < b.len() && b[i] != '"' {
                if b[i] == '\\' {
                    out.push(b[i]);
                    i += 1;
                }
                if i < b.len() {
                    out.push(b[i]);
                }
                i += 1;
            }
            if i < b.len() {
                out.push('"');
            }
            i += 1;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// O mesmo para Python: tira `#` e strings de três aspas, e esvazia as outras strings.
fn sem_comentarios_py(src: &str) -> String {
    let re = Regex::new(r##"(?s)""".*?"""|'''.*?'''|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|#[^\n]*"##).unwrap();
    re.replace_all(src, |c: &regex::Captures| {
        let t = &c[0];
        if t.starts_with('#') || t.starts_with("\"\"\"") || t.starts_with("'''") {
            ""
        } else {
            "''"
        }
    })
    .into_owned()
}

/// Separa parâmetros por vírgula, ignorando vírgulas dentro de <>, [] e ().
fn separar_params(s: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut prof = 0i32;
    let mut atual = String::new();
    for c in s.chars() {
        match c {
            '<' | '[' | '(' => prof += 1,
            '>' | ']' | ')' => prof -= 1,
            ',' if prof == 0 => {
                v.push(atual.trim().to_string());
                atual.clear();
                continue;
            }
            _ => {}
        }
        atual.push(c);
    }
    if !atual.trim().is_empty() {
        v.push(atual.trim().to_string());
    }
    v
}

struct Funcao {
    nome: String,
    params: Vec<String>,
    retorno: String,
    genericos: Vec<String>,
    /// onde a definição começa e onde o corpo começa (logo depois do `{`)
    def_ini: usize,
    corpo_ini: usize,
    texto: String,
}

/// Escolhe a função de entrada: a que tem o nome do arquivo; senão, entre as
/// candidatas, a única que nenhuma outra função chama.
fn escolher<'a>(funcs: &'a [Funcao], cands: Vec<&'a Funcao>, src: &str, nome_arquivo: &str) -> Option<&'a Funcao> {
    let alvo = normalizar(nome_arquivo);
    if let Some(f) = cands.iter().find(|f| normalizar(&f.nome) == alvo) {
        return Some(f);
    }
    if cands.len() == 1 {
        return Some(cands[0]);
    }
    let raiz: Vec<&&Funcao> = cands
        .iter()
        .filter(|f| {
            let chamada = Regex::new(&format!(r"\b{}\s*\(", regex::escape(&f.nome))).unwrap();
            !funcs.iter().filter(|g| g.nome != f.nome).any(|g| {
                let fim = funcs
                    .iter()
                    .map(|h| h.def_ini)
                    .filter(|&p| p > g.corpo_ini)
                    .min()
                    .unwrap_or(src.len());
                chamada.is_match(&src[g.corpo_ini..fim])
            })
        })
        .collect();
    if raiz.len() == 1 {
        Some(raiz[0])
    } else {
        None
    }
}

pub fn detectar(lang: Lang, src_original: &str, nome_arquivo: &str) -> Deteccao {
    let src = if lang == Lang::Python { sem_comentarios_py(src_original) } else { sem_comentarios(src_original) };
    if src.trim().is_empty() {
        return Deteccao::Vazio;
    }
    match lang {
        Lang::C => detectar_c(&src, nome_arquivo),
        Lang::Rust => detectar_rust(&src, nome_arquivo),
        Lang::Python => detectar_python(&src, nome_arquivo),
        Lang::Blood => detectar_blood(&src, nome_arquivo),
    }
}

fn detectar_c(src: &str, nome_arquivo: &str) -> Deteccao {
    let re = Regex::new(r"(?m)^[ \t]*((?:static\s+|inline\s+)*)([A-Za-z_][\w \t\*]*?)\s*\b([A-Za-z_]\w*)\s*\(([^()]*)\)\s*\{").unwrap();
    let funcs: Vec<Funcao> = re
        .captures_iter(src)
        .filter(|c| !matches!(&c[3], "if" | "while" | "for" | "switch" | "main"))
        .map(|c| Funcao {
            nome: c[3].to_string(),
            params: separar_params(&c[4]),
            retorno: c[2].trim().to_string(),
            genericos: vec![],
            def_ini: c.get(0).unwrap().start(),
            corpo_ini: c.get(0).unwrap().end(),
            texto: c.get(0).unwrap().as_str().trim().trim_end_matches('{').trim().to_string(),
        })
        .collect();
    if funcs.is_empty() {
        return Deteccao::Erro("nenhuma função encontrada no arquivo".into());
    }
    let ponteiro = |p: &String| p.contains('*') || p.contains('[');
    let cands: Vec<&Funcao> = funcs
        .iter()
        .filter(|f| f.retorno == "void" && (2..=3).contains(&f.params.len()) && ponteiro(&f.params[0]))
        .collect();
    let Some(f) = escolher(&funcs, cands, src, nome_arquivo) else {
        return Deteccao::Erro(format!(
            "não achei a função de entrada. Esperado: `void {}(int *V, int N)` ou `(int *V, int inicio, int fim)`",
            nome_arquivo
        ));
    };
    // tipo do elemento: o primeiro parâmetro sem nome, `*`, `[]` e `const`
    let p0 = f.params[0].replace('*', " ").replace("[]", " ");
    let mut toks: Vec<&str> = p0.split_whitespace().filter(|t| *t != "const").collect();
    toks.pop(); // nome do parâmetro
    if toks.is_empty() {
        return Deteccao::Erro(format!("não entendi o tipo do vetor em `{}`", f.params[0]));
    }
    let tipo = toks.join(" ");
    if tipo.contains("float") || tipo.contains("double") || tipo.contains("char") && !tipo.contains("signed") {
        return Deteccao::Erro(format!("o visualizador só trabalha com vetores de inteiros (achei `{tipo}`)"));
    }
    Deteccao::Ok(Assinatura {
        funcao: f.nome.clone(),
        tipo_elem: tipo,
        forma: if f.params.len() == 2 { Forma::VetorTamanho } else { Forma::VetorIntervalo },
        tipos_indice: vec![],
        texto: f.texto.clone(),
    })
}

const INTS_RUST: [&str; 12] = ["i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize"];

/// Todas as `fn` do arquivo, menos `main` (Rust e Blood têm a mesma forma).
fn funcoes_fn(src: &str) -> Vec<Funcao> {
    let re = Regex::new(r"fn\s+([A-Za-z_]\w*)\s*(<[^{(]*>)?\s*\(([^)]*)\)\s*(->\s*[^{]+)?\{").unwrap();
    re.captures_iter(src)
        .filter(|c| &c[1] != "main")
        .map(|c| {
            let genericos = c
                .get(2)
                .map(|g| {
                    separar_params(g.as_str().trim_start_matches('<').trim_end_matches('>'))
                        .iter()
                        .map(|p| p.split(':').next().unwrap_or("").trim().to_string())
                        .collect()
                })
                .unwrap_or_default();
            Funcao {
                nome: c[1].to_string(),
                params: separar_params(&c[3]),
                retorno: c.get(4).map(|r| r.as_str().trim_start_matches("->").trim().to_string()).unwrap_or_default(),
                genericos,
                def_ini: c.get(0).unwrap().start(),
                corpo_ini: c.get(0).unwrap().end(),
                texto: c.get(0).unwrap().as_str().trim().trim_end_matches('{').trim().to_string(),
            }
        })
        .collect()
}

/// O tipo em `nome: tipo`.
fn tipo_de(p: &str) -> String {
    p.splitn(2, ':').nth(1).map(|t| t.trim().to_string()).unwrap_or_default()
}

fn detectar_rust(src: &str, nome_arquivo: &str) -> Deteccao {
    let funcs = funcoes_fn(src);
    if funcs.is_empty() {
        return Deteccao::Erro("nenhuma função encontrada no arquivo".into());
    }
    // extrai T de `&mut [T]`, `&mut Vec<T>` ou `&[T]`
    let elem = |t: &str| -> Option<(String, bool)> {
        let t = t.replace(' ', "");
        for (pre, suf, muta) in [("&mut[", "]", true), ("&mutVec<", ">", true), ("&[", "]", false), ("&Vec<", ">", false)] {
            if let Some(r) = t.strip_prefix(pre).and_then(|r| r.strip_suffix(suf)) {
                return Some((r.to_string(), muta));
            }
        }
        None
    };
    let cands: Vec<&Funcao> = funcs
        .iter()
        .filter(|f| (1..=3).contains(&f.params.len()) && elem(&tipo_de(&f.params[0])).is_some())
        .collect();
    let Some(f) = escolher(&funcs, cands, src, nome_arquivo) else {
        return Deteccao::Erro(format!(
            "não achei a função de entrada. Esperado algo como `fn {}(v: &mut [i32])`",
            nome_arquivo
        ));
    };
    let (t, muta) = elem(&tipo_de(&f.params[0])).unwrap();
    let tipo = if INTS_RUST.contains(&t.as_str()) {
        t
    } else if f.genericos.contains(&t) {
        "i32".to_string()
    } else {
        return Deteccao::Erro(format!("o visualizador só trabalha com vetores de inteiros (achei `{t}`)"));
    };
    let forma = if !muta {
        if f.params.len() == 1 && f.retorno.starts_with("Vec") {
            Forma::DevolveNovo
        } else {
            return Deteccao::Erro("a função recebe o vetor sem `&mut` e não devolve um `Vec` novo".into());
        }
    } else {
        match f.params.len() {
            1 => Forma::SoVetor,
            2 => Forma::VetorTamanho,
            _ => Forma::VetorIntervalo,
        }
    };
    Deteccao::Ok(Assinatura { funcao: f.nome.clone(), tipo_elem: tipo, forma, tipos_indice: vec![], texto: f.texto.clone() })
}

/// Em Python os tipos não aparecem: vale o número de parâmetros sem valor padrão.
/// Se a função devolver uma lista nova, quem percebe é o runner.
fn detectar_python(src: &str, nome_arquivo: &str) -> Deteccao {
    let re = Regex::new(r"(?m)^def\s+([^\W\d]\w*)\s*\(([^)]*)\)\s*(?:->[^:]+)?:").unwrap();
    let funcs: Vec<Funcao> = re
        .captures_iter(src)
        .filter(|c| &c[1] != "main")
        .map(|c| Funcao {
            nome: c[1].to_string(),
            params: separar_params(&c[2]).into_iter().filter(|p| !p.contains('=') && !p.starts_with('*') && p != "/").collect(),
            retorno: String::new(),
            genericos: vec![],
            def_ini: c.get(0).unwrap().start(),
            corpo_ini: c.get(0).unwrap().end(),
            texto: c[0].trim_end_matches(':').split_whitespace().collect::<Vec<_>>().join(" "),
        })
        .collect();
    if funcs.is_empty() {
        return Deteccao::Erro("nenhuma função encontrada no arquivo".into());
    }
    let cands: Vec<&Funcao> = funcs.iter().filter(|f| (1..=3).contains(&f.params.len())).collect();
    let Some(f) = escolher(&funcs, cands, src, nome_arquivo) else {
        return Deteccao::Erro(format!(
            "não achei a função de entrada. Esperado: `def {nome_arquivo}(V)`, `(V, N)` ou `(V, inicio, fim)`"
        ));
    };
    Deteccao::Ok(Assinatura {
        funcao: f.nome.clone(),
        tipo_elem: "int".into(),
        forma: match f.params.len() {
            1 => Forma::SoVetor,
            2 => Forma::VetorTamanho,
            _ => Forma::VetorIntervalo,
        },
        tipos_indice: vec![],
        texto: f.texto.clone(),
    })
}

const INTS_BLOOD: [&str; 8] = ["i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64"];

fn detectar_blood(src: &str, nome_arquivo: &str) -> Deteccao {
    let funcs = funcoes_fn(src);
    if funcs.is_empty() {
        return Deteccao::Erro("nenhuma função encontrada no arquivo".into());
    }
    // extrai T de `[T]` ou `Vec<T>`
    let elem = |t: &str| -> Option<(String, bool)> {
        let t = t.replace(' ', "");
        [("[", "]", false), ("Vec<", ">", true)]
            .iter()
            .find_map(|(pre, suf, vec)| Some((t.strip_prefix(pre)?.strip_suffix(suf)?.to_string(), *vec)))
    };
    let cands: Vec<&Funcao> = funcs
        .iter()
        .filter(|f| (1..=3).contains(&f.params.len()) && elem(&tipo_de(&f.params[0])).is_some())
        .collect();
    let Some(f) = escolher(&funcs, cands, src, nome_arquivo) else {
        return Deteccao::Erro(format!(
            "não achei a função de entrada. Esperado algo como `fn {nome_arquivo}(mut v: [i32], n: u64)`"
        ));
    };
    let (t, vec) = elem(&tipo_de(&f.params[0])).unwrap();
    if vec {
        return Deteccao::Erro(format!("troque `Vec<{t}>` por `[{t}]` no parâmetro: um Vec não pode morar na memória rastreada"));
    }
    let tipo = if INTS_BLOOD.contains(&t.as_str()) {
        t
    } else if f.genericos.contains(&t) {
        "i32".to_string()
    } else {
        return Deteccao::Erro(format!("o visualizador só trabalha com vetores de inteiros (achei `{t}`)"));
    };
    let tipos_indice: Vec<String> = f.params[1..].iter().map(|p| tipo_de(p)).collect();
    if let Some(t) = tipos_indice.iter().find(|t| !INTS_BLOOD.contains(&t.as_str())) {
        return Deteccao::Erro(format!("depois do vetor só podem vir inteiros (achei `{t}`)"));
    }
    let forma = if f.params[0].starts_with("mut ") {
        match f.params.len() {
            1 => Forma::SoVetor,
            2 => Forma::VetorTamanho,
            _ => Forma::VetorIntervalo,
        }
    } else if f.params.len() == 1 && f.retorno.starts_with("Vec") {
        Forma::DevolveNovo
    } else {
        return Deteccao::Erro("a função recebe o vetor sem `mut` e não devolve um `Vec` novo".into());
    };
    // com `namespace X` no arquivo, a função é chamada como X.f
    let ns = Regex::new(r"(?m)^\s*namespace\s+([\w.]+)").unwrap();
    let prefixo = ns.captures(src).map(|c| format!("{}.", &c[1])).unwrap_or_default();
    Deteccao::Ok(Assinatura { funcao: format!("{prefixo}{}", f.nome), tipo_elem: tipo, forma, tipos_indice, texto: f.texto.clone() })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn ok(d: Deteccao) -> Assinatura {
        match d {
            Deteccao::Ok(a) => a,
            outro => panic!("{outro:?}"),
        }
    }

    #[test]
    fn c_bubble() {
        let a = ok(detectar(Lang::C, "void bubbleSort(int *V, int N) {\n}\n", "BubbleSort"));
        assert_eq!(a.funcao, "bubbleSort");
        assert_eq!(a.tipo_elem, "int");
        assert_eq!(a.forma, Forma::VetorTamanho);
    }

    #[test]
    fn c_merge_com_auxiliar() {
        let src = "void merge(int *V, int ini, int meio, int fim) { }\nvoid ordena(int V[], int ini, int fim) { merge(V, ini, 0, fim); ordena(V, ini, fim); }\n";
        let a = ok(detectar(Lang::C, src, "MergeSort"));
        assert_eq!(a.funcao, "ordena");
        assert_eq!(a.forma, Forma::VetorIntervalo);
    }

    #[test]
    fn c_auxiliar_antes_da_principal() {
        let src = "void troca(int *a, int *b){ }\nvoid ordena(int V[], int ini, int fim){ troca(&V[0], &V[1]); }\n";
        assert_eq!(ok(detectar(Lang::C, src, "Intervalo")).funcao, "ordena");
    }

    #[test]
    fn c_vazio() {
        assert!(matches!(detectar(Lang::C, "  \n// nada\n", "X"), Deteccao::Vazio));
    }

    #[test]
    fn rust_formas() {
        let a = ok(detectar(Lang::Rust, "pub fn bubble_sort(v: &mut [i32]) { }", "BubbleSort"));
        assert_eq!((a.funcao.as_str(), a.forma.clone()), ("bubble_sort", Forma::SoVetor));
        let a = ok(detectar(Lang::Rust, "fn quick<T: Ord>(v: &mut Vec<T>, lo: usize, hi: usize) { }", "QuickSort"));
        assert_eq!((a.tipo_elem.as_str(), a.forma.clone()), ("i32", Forma::VetorIntervalo));
        let a = ok(detectar(Lang::Rust, "fn counting_sort(v: &[u32]) -> Vec<u32> { vec![] }", "CountingSort"));
        assert_eq!((a.tipo_elem.as_str(), a.forma.clone()), ("u32", Forma::DevolveNovo));
    }
    #[test]
    fn python_formas() {
        let a = ok(detectar(Lang::Python, "def selectionSort(V, N):\n    pass\n", "SelectionSort"));
        assert_eq!((a.funcao.as_str(), a.forma), ("selectionSort", Forma::VetorTamanho));
        let src = r#"
"""def errada(a): '''"""
def quick_sort(v: list[int], ini: int = 0, fim: int | None = None) -> None:  # def x(a):
    m = 7 // 2
"#;
        let a = ok(detectar(Lang::Python, src, "QuickSort"));
        assert_eq!(a.chamada(Lang::Python, true), "quick_sort(v)");
        let src = "def troca(V, i, j):\n    pass\ndef ordena(V, ini, fim):\n    troca(V, ini, fim)\n    ordena(V, ini, fim)\n";
        let a = ok(detectar(Lang::Python, src, "QuickSort"));
        assert_eq!(a.chamada(Lang::Python, false), "ordena(v, 0, n)");
        assert!(matches!(detectar(Lang::Python, "# nada\n'''\nnada\n'''\n", "X"), Deteccao::Vazio));
    }

    #[test]
    fn blood_formas() {
        let a = ok(detectar(Lang::Blood, "fn bubbleSort(mut v: [i32], n: u64) {\n}\n", "BubbleSort"));
        assert_eq!(a.chamada(Lang::Blood, true), "bubbleSort(mut v, n)");
        let src = "namespace sorts\npriv fn troca(mut v: [i64], a: i32, b: i32) { }\npub fn quick(mut v: [i64], ini: i32, fim: i32) { troca(mut v, ini, fim) }\n";
        let a = ok(detectar(Lang::Blood, src, "QuickSort"));
        assert_eq!(a.tipo_elem, "i64");
        assert_eq!(a.chamada(Lang::Blood, true), "sorts.quick(mut v, 0, (n - 1).to_i32())");
        let a = ok(detectar(Lang::Blood, "fn merge_sort(v: [i32]) -> Vec<i32> { }", "MergeSort"));
        assert_eq!(a.forma, Forma::DevolveNovo);
        assert!(matches!(detectar(Lang::Blood, "fn f(mut v: Vec<i32>) { }", "X"), Deteccao::Erro(_)));
    }
}
