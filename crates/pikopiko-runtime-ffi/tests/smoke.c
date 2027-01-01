/* pikopiko_runtime.h を使う C の試験：渡したメモリでバイナリを鳴らし、音が出ることを確かめる。 */
#include <stdio.h>
#include <stdlib.h>
#include "pikopiko_runtime.h"

/* 状態の置き場所（静的な配列。大きさは実行時に piko_rt_state_size で確かめる） */
static _Alignas(16) uint8_t mem[64 * 1024];
static int16_t buf[2 * 512];

int main(int argc, char **argv) {
    if (argc < 2) return 2;
    FILE *f = fopen(argv[1], "rb");
    if (!f) return 3;
    static uint8_t song[64 * 1024];
    size_t len = fread(song, 1, sizeof song, f);
    fclose(f);
    if (piko_rt_state_size() > sizeof mem) return 4;
    PikoRt *rt = NULL;
    if (piko_rt_init(mem, sizeof mem, song, len, 22050, PIKO_RT_SYNTH_AUTO, &rt) != PIKO_RT_STATUS_OK) return 5;
    piko_rt_set_notify(rt, PIKO_RT_NOTIFY_FINISHED);
    long peak = 0;
    for (int i = 0; i < 400 && !piko_rt_is_finished(rt); i++) {
        if (piko_rt_render_i16(rt, buf, 512) != PIKO_RT_STATUS_OK) return 6;
        for (int k = 0; k < 2 * 512; k++) {
            long v = labs((long)buf[k]);
            if (v > peak) peak = v;
        }
    }
    PikoRtNotice n;
    int finished = 0;
    while (piko_rt_poll_notice(rt, &n) == 1) {
        if (n.kind == PIKO_RT_NOTICE_KIND_FINISHED) finished = 1;
    }
    if (peak < 100 || !finished) return 7;
    printf("ok %ld\n", peak);
    return 0;
}
