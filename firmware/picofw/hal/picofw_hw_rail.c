/**
 * @file picofw_hw_rail.c
 * @brief ADC0 SW_UART voltage sampling, rail snapshots, and Hi-Z bus pin sensing for P7501 HAL.
 *
 * Keeps IRQ/latch ownership strictly inside `picofw_hw.c` while enforcing `NSW5V` (`GP3`)
 * Hi-Z Input and anti-backpower pull-up checks during voltage and pin sampling.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#include "hal/picofw_hw.h"
#include "hardware/adc.h"
#include "hardware/gpio.h"
#include "pico/stdlib.h"
#include "pico/time.h"

void picofw_hw_restore_sw_uart_adc0(void) {
    /* Clear SIO output enable BEFORE adc_gpio_init() so GP26 can never stay latched LOW */
    gpio_set_function(P7501_PIN_SW_UART_ADC, GPIO_FUNC_SIO);
    gpio_set_dir(P7501_PIN_SW_UART_ADC, GPIO_IN);
    gpio_disable_pulls(P7501_PIN_SW_UART_ADC);
    adc_gpio_init(P7501_PIN_SW_UART_ADC);
}

uint32_t picofw_hw_sample_sw_uart_mv(bool pull_down, bool pull_up) {
    picofw_hw_restore_sw_uart_adc0();
    adc_select_input(PICOFW_ADC_CH_VDD);

    if (pull_down) {
        gpio_pull_down(P7501_PIN_SW_UART_ADC);
    } else if (pull_up) {
        gpio_pull_up(P7501_PIN_SW_UART_ADC);
    } else {
        gpio_disable_pulls(P7501_PIN_SW_UART_ADC);
    }
    sleep_us(PICOFW_ADC_PULLDOWN_SETTLE_US);

    /* Discard first conversion after mux/pull switch before averaging */
    (void)adc_read();
    uint32_t accumulator = 0U;
    for (uint8_t i = 0U; i < PICOFW_ADC_SAMPLE_COUNT; ++i) {
        accumulator += (uint32_t)adc_read();
    }

    gpio_disable_pulls(P7501_PIN_SW_UART_ADC);
    const uint32_t denom = 4096UL * (uint32_t)PICOFW_ADC_SAMPLE_COUNT;
    return (uint32_t)((((uint64_t)accumulator * (uint64_t)PICOFW_SSOT_VDD_NOMINAL_MV) + (denom / 2ULL)) / denom);
}

uint32_t picofw_hw_read_vdd_mv(void) {
    /* Never clobber an active JIGPIN LOW assertion on GP26! */
    if (gpio_is_dir_out(P7501_PIN_SW_UART_ADC)) {
        return 0u;
    }
    /* Brief pull-down discriminates an open floating pin (~0mV) from connected P7501 (~2680mV) */
    const uint32_t mv_pd = picofw_hw_sample_sw_uart_mv(true, false);
    if (mv_pd < PICOFW_SSOT_VDD_PULLDOWN_MIN_MV) {
        return mv_pd;
    }
    return picofw_hw_sample_sw_uart_mv(false, false);
}

bool picofw_hw_is_target_powered(void) {
    const uint32_t mv = picofw_hw_read_vdd_mv();
    return (mv >= PICOFW_SSOT_VDD_MIN_MV) && (mv < PICOFW_SSOT_VDD_FLOATING_CEIL_MV);
}

void picofw_hw_rail_snapshot(picofw_rail_snap_t *out, bool active_vdd_sample) {
    if (out == NULL) {
        return;
    }
    const bool jig = gpio_is_dir_out(P7501_PIN_SW_UART_ADC);
    picofw_hw_read_dropout_snapshot(&out->dropouts, &out->acked_dropouts);
    out->nsw5v_high = gpio_get(P7501_PIN_NSW5V);
    out->jig_strapped_low = jig;
    if (jig) {
        out->vdd_mv = 0u;
    } else if (active_vdd_sample) {
        out->vdd_mv = picofw_hw_read_vdd_mv();
    } else {
        out->vdd_mv = picofw_hw_hotplug_fsm()->last_vdd_mv;
    }
}

bool picofw_hw_is_rail_healthy(void) {
    picofw_rail_snap_t snap;
    picofw_hw_rail_snapshot(&snap, true);
    return picofw_rail_is_healthy(&snap);
}

void picofw_hw_sample_bus_pins(picofw_bus_pin_sample_t *out) {
    if (out == NULL) {
        return;
    }
    picofw_hw_enforce_nsw5v_hiz();
    out->jig_latched = gpio_is_dir_out(P7501_PIN_SW_UART_ADC);
    out->vdd_mv = out->jig_latched ? 0u : picofw_hw_read_vdd_mv();
    out->nsw5v_high = gpio_get(P7501_PIN_NSW5V);
    const bool powered = out->nsw5v_high || (out->vdd_mv >= PICOFW_SSOT_VDD_MIN_MV);
    /* Avoid engaging GP26 internal pull-up into an unpowered or JIG-held board (anti-backpower). */
    out->sw_pu_mv = (out->jig_latched || !powered)
        ? out->vdd_mv
        : picofw_hw_sample_sw_uart_mv(false, true);
    out->rxd_high = gpio_get(P7501_PIN_RXD);
    out->txd_high = gpio_get(P7501_PIN_TXD);
    out->xreset_high = gpio_get(P7501_PIN_XRESET);
}
