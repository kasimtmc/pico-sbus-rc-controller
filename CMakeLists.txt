cmake_minimum_required(VERSION 3.13)

set(PICO_BOARD pico2 CACHE STRING "Hedef kart")
include(pico_sdk_import.cmake)

project(rc_controller C CXX ASM)
set(CMAKE_C_STANDARD 11)
pico_sdk_init()

add_executable(rc_controller
    src/main.c
    src/sbus.c
    src/ibus.c
    src/ibus_sensor.c
    src/rxsel.c
    src/sensors.c
    src/control.c
    src/lights.c
    src/fan.c
    src/crc.c
    src/cobs.c
    src/frame.c
    src/settings.c
    src/params.c
    src/store.c
    src/proto.c
    src/hw_rx.c
    src/hw_ibus_sens.c
    src/hw_adc.c
    src/hw_pwm.c
    src/hw_ws2812.c
    src/hw_usb.c
    src/hw_flash.c
)
pico_generate_pio_header(rc_controller ${CMAKE_CURRENT_LIST_DIR}/src/ws2812.pio)
pico_generate_pio_header(rc_controller ${CMAKE_CURRENT_LIST_DIR}/src/ibus_sens.pio)
target_include_directories(rc_controller PRIVATE src)
target_compile_options(rc_controller PRIVATE -Wall -Wextra)
# USB portu sadece ikili protokole ait: CRLF çevirisi yok.
# STDOUT_TIMEOUT: hw_usb_write yalnızca boş yer kadar yazar, bu sınıra hiç gelinmemeli; yine de en fazla 2 ms.
target_compile_definitions(rc_controller PRIVATE
    PICO_STDIO_ENABLE_CRLF_SUPPORT=0
    PICO_STDIO_USB_STDOUT_TIMEOUT_US=2000
    FW_VERSION="0.4.0"
    RC_BOARD_NAME="${PICO_BOARD}"
)
target_link_libraries(rc_controller
    pico_stdlib
    hardware_uart
    hardware_pwm
    hardware_pio
    hardware_adc
    hardware_clocks
    hardware_watchdog
    hardware_flash
    pico_flash
)
pico_enable_stdio_usb(rc_controller 1)
pico_enable_stdio_uart(rc_controller 0)
pico_add_extra_outputs(rc_controller)

# Firmware, ayar kaydının bulunduğu son iki flash sektörüne taşmamalı.
if (PICO_FLASH_SIZE_BYTES)
    set(RC_FLASH_SIZE "${PICO_FLASH_SIZE_BYTES}")
else()
    set(RC_FLASH_SIZE "${PICO_DEFAULT_FLASH_SIZE_BYTES}")
endif()
math(EXPR RC_BIN_LIMIT "${RC_FLASH_SIZE} - 8192")
file(WRITE ${CMAKE_BINARY_DIR}/check_size.cmake [=[
file(SIZE "${BIN}" size)
if (size GREATER LIMIT)
    message(FATAL_ERROR "${BIN}: ${size} bayt, sınır ${LIMIT} (flash - 8192): ayar sektörlerine taşıyor")
endif()
message(STATUS "Boyut kontrolü: ${size} / ${LIMIT} bayt")
]=])
add_custom_command(TARGET rc_controller POST_BUILD
    COMMAND ${CMAKE_COMMAND} -DBIN=$<TARGET_FILE_DIR:rc_controller>/rc_controller.bin
            -DLIMIT=${RC_BIN_LIMIT} -P ${CMAKE_BINARY_DIR}/check_size.cmake
    VERBATIM
)
