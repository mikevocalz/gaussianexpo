cmake_minimum_required(VERSION 3.22.1)
project(gaussianexpo)

add_library(gaussianexpo SHARED src/main/cpp/cpp-adapter.cpp)

find_package(ReactAndroid REQUIRED CONFIG)
target_link_libraries(gaussianexpo ReactAndroid::jsi ReactAndroid::reactnative)
