cmake_minimum_required(VERSION 3.16)
project(modalsdf C)

set(CMAKE_C_STANDARD 99)
set(CMAKE_C_STANDARD_REQUIRED ON)

add_library(modalsdf INTERFACE)
target_include_directories(modalsdf INTERFACE ${CMAKE_CURRENT_SOURCE_DIR}/include)

enable_testing()
add_executable(test_modalsdf tests/test_modalsdf.c)
target_link_libraries(test_modalsdf PRIVATE modalsdf)
if(UNIX)
  target_link_libraries(test_modalsdf PRIVATE m)
endif()
if(MSVC)
  target_compile_options(test_modalsdf PRIVATE /W4 /WX)
else()
  target_compile_options(test_modalsdf PRIVATE -Wall -Wextra -Werror -O3)
endif()

add_test(NAME modalsdf_unit_tests COMMAND test_modalsdf WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR})
