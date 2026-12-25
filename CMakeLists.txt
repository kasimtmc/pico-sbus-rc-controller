cmake_minimum_required(VERSION 3.13)

set(PICO_BOARD pico2 CACHE STRING "Hedef kart")
include(pico_sdk_import.cmake)

project(rc_controller C CXX ASM)
set(CMAKE_C_STANDARD 11)
pico_sdk_init()

add_executable(rc_controller
    src/main.c
    src/sbus.c
    src/control.c
    src/lights.c
    src/debug.c
    src/fan.c
    src/hw_sbus.c
    src/hw_pwm.c
    src/hw_ws2812.c
)
pico_generate_pio_header(rc_controller ${CMAKE_CURRENT_LIST_DIR}/src/ws2812.pio)
target_include_directories(rc_controller PRIVATE src)
target_compile_options(rc_controller PRIVATE -Wall -Wextra)
# USB çıktısı bilgisayar okumuyorsa en fazla 2 ms beklesin (varsayılan 500 ms watchdog'u tetiklerdi).
target_compile_definitions(rc_controller PRIVATE PICO_STDIO_USB_STDOUT_TIMEOUT_US=2000)
target_link_libraries(rc_controller
    pico_stdlib
    hardware_uart
    hardware_pwm
    hardware_pio
    hardware_clocks
    hardware_watchdog
)
pico_enable_stdio_usb(rc_controller 1)
pico_enable_stdio_uart(rc_controller 0)
pico_add_extra_outputs(rc_controller)
