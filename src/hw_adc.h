#ifndef HW_ADC_H
#define HW_ADC_H
/* GP26 (ADC0, pil bölücüsü) ve iç sıcaklık sensörü; ham 12 bit değer. */
#include <stdint.h>
void hw_adc_init(void);
uint16_t hw_adc_batt_raw(void);
uint16_t hw_adc_temp_raw(void);
#endif
