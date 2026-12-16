cmake_minimum_required(VERSION 3.21)
project(haversine_formula CXX)

# Optimization flags come from the preset (see CMakePresets.json).
set(HAVERSINE_OPT_FLAGS "-O2 -g" CACHE STRING "Optimization flags")
separate_arguments(_opt_flags UNIX_COMMAND "${HAVERSINE_OPT_FLAGS}")

# Unity build: the main listing #includes the other listings directly.
add_executable(haversine listing_0067_simple_haversine_main.cpp)
target_compile_options(haversine PRIVATE ${_opt_flags})
target_link_libraries(haversine PRIVATE m)
