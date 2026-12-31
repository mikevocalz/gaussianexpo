cmake_minimum_required(VERSION 3.22.1)
project(GaussianExpo LANGUAGES C CXX)

set(ENGINE_LIBRARY "${CMAKE_CURRENT_SOURCE_DIR}/libs/${ANDROID_ABI}/libgaussian_engine.a")
if(NOT EXISTS "${ENGINE_LIBRARY}")
  message(FATAL_ERROR "The Rust engine is not built for ${ANDROID_ABI}. Run `npm run build:android` in gaussianexpo.")
endif()
add_library(gaussian_engine STATIC IMPORTED)
set_target_properties(gaussian_engine PROPERTIES IMPORTED_LOCATION "${ENGINE_LIBRARY}")

add_library(GaussianExpo SHARED
  src/main/cpp/EngineView.cpp
  src/main/cpp/OnLoad.cpp
  ../cpp/GaussianExpoSplatApi.cpp
  ../cpp/HybridAvatar.cpp
  ../cpp/HybridAvatarDriver.cpp
  ../cpp/HybridGaussianScene.cpp
  ../cpp/HybridGnmRig.cpp
  ../cpp/HybridRigBinding.cpp
)
target_include_directories(GaussianExpo PRIVATE ../cpp)

include("${CMAKE_CURRENT_SOURCE_DIR}/../nitrogen/generated/android/GaussianExpo+autolinking.cmake")

target_link_libraries(GaussianExpo gaussian_engine android log)
target_link_options(GaussianExpo PRIVATE "-Wl,--gc-sections" "-Wl,--exclude-libs,libgaussian_engine.a")
