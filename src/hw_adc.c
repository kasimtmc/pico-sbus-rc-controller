#include "hw_adc.h"
#include "config.h"
#include "hardware/adc.h"

#ifndef ADC_TEMPERATURE_CHANNEL_NUM
#define ADC_TEMPERATURE_CHANNEL_NUM 4
#endif

void hw_adc_init(void) {
    adc_init();
    adc_gpio_init(PIN_BATT_ADC);
    adc_set_temp_sensor_enabled(true);
}

uint16_t hw_adc_batt_raw(void) {
    adc_select_input(PIN_BATT_ADC - 26);
    return adc_read();
}

uint16_t hw_adc_temp_raw(void) {
    adc_select_input(ADC_TEMPERATURE_CHANNEL_NUM);
    return adc_read();
}
