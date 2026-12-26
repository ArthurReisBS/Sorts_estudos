// Ponte entre o runner em C (runner_c.c) e o sort em Blood. O Blood é compilado
// como biblioteca estática que exporta vt_blood_entry(); aqui ela vira o
// vt_entry() que o runner_c.c chama. O visualizador troca as marcas __VT_*__.

#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

typedef __VT_ELEM__ vt_elem;
const int vt_elem_size = sizeof(vt_elem);
const int vt_elem_signed = ((vt_elem)-1) < 0;

// 1 quando o sort devolve um Vec novo em vez de alterar o vetor
static const int devolve_novo = __VT_DEVOLVE__;

void vt_blood_entry(vt_elem *v, size_t n, vt_elem *novo, size_t n_novo);
int32_t blood_last_trap_code(void);
const char *blood_last_trap_msg(void);

int vt_owns(const void *p);
void vt_stop(void);
void vt_dump(void);
void vt_print_text(const char *s);

void vt_entry(void *v, long n) {
    vt_elem *novo = devolve_novo ? calloc((size_t)n, sizeof(vt_elem)) : NULL;
    vt_blood_entry(v, (size_t)n, novo, devolve_novo ? (size_t)n : 0);

    // índice fora do vetor, overflow etc. não derrubam o programa: a função
    // exportada só retorna, e o motivo fica guardado aqui
    int trap = blood_last_trap_code() != 0;
    int rastreando = vt_owns(v);
    if (trap) {
        if (rastreando) {
            vt_stop();
            vt_dump();
        }
        vt_print_text("ERRO ");
        vt_print_text(blood_last_trap_msg());
        vt_print_text("\n");
        if (!rastreando) {
            vt_print_text("END\n");
            _exit(0);
        }
    } else if (devolve_novo) {
        // a cópia de volta é do visualizador, não do sort: não entra no rastro
        if (rastreando) vt_stop();
        memcpy(v, novo, (size_t)n * sizeof(vt_elem));
    }
    free(novo);
}
