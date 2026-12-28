cmake_minimum_required(VERSION 3.13)
project(rc_controller_host_tests C)
set(CMAKE_C_STANDARD 11)
enable_testing()

set(SRC ${CMAKE_CURRENT_SOURCE_DIR}/../src)
add_compile_options(-Wall -Wextra -Werror)
include_directories(${SRC})

function(host_test name)
    add_executable(${name} ${name}.c ${ARGN})
    add_test(NAME ${name} COMMAND ${name})
endfunction()

host_test(test_sbus ${SRC}/sbus.c)
host_test(test_ibus ${SRC}/ibus.c)
host_test(test_rxsel ${SRC}/rxsel.c)
host_test(test_ibus_sensor ${SRC}/ibus_sensor.c)
host_test(test_sensors ${SRC}/sensors.c)
host_test(test_control ${SRC}/control.c ${SRC}/settings.c)
host_test(test_lights ${SRC}/lights.c ${SRC}/settings.c)
host_test(test_settings ${SRC}/settings.c ${SRC}/fan.c)
host_test(test_fan ${SRC}/fan.c)

host_test(test_frame ${SRC}/crc.c ${SRC}/cobs.c ${SRC}/frame.c)
target_compile_definitions(test_frame PRIVATE VECTORS="${CMAKE_CURRENT_SOURCE_DIR}/vectors/frames.txt")

host_test(test_params ${SRC}/params.c ${SRC}/settings.c)
host_test(test_store ${SRC}/store.c ${SRC}/params.c ${SRC}/settings.c ${SRC}/crc.c)

host_test(test_proto ${SRC}/proto.c ${SRC}/frame.c ${SRC}/crc.c ${SRC}/cobs.c ${SRC}/params.c ${SRC}/settings.c)
