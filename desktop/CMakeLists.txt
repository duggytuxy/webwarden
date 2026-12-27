cmake_minimum_required(VERSION 3.21)
project(WEBwarden VERSION 0.0.1 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_AUTORCC ON)

set(CMAKE_FIND_USE_PACKAGE_REGISTRY FALSE)
set(CMAKE_FIND_USE_SYSTEM_PACKAGE_REGISTRY FALSE)
find_package(Qt6 6.12 REQUIRED COMPONENTS Core Widgets)

if(MSVC)
    add_compile_options(/W4 /utf-8 /permissive-)
elseif(CMAKE_CXX_COMPILER_ID MATCHES "^(GNU|Clang|AppleClang)$")
    add_compile_options(-Wall -Wextra -Wpedantic -fstack-protector-strong -fno-strict-overflow)
    if(MINGW)
        add_link_options(-Wl,--dynamicbase,--high-entropy-va,--nxcompat)
    elseif(CMAKE_SYSTEM_NAME STREQUAL "Linux")
        add_compile_options(-fPIC)
        add_link_options(-pie -Wl,-z,relro,-z,now)
    endif()
endif()

# Place the separately built WardenCore executable beside the programs in a trusted directory.
set(window_sources window.cpp icons.cpp session.cpp assets.qrc)

qt6_add_executable(WEBwarden WIN32 main.cpp ${window_sources})
target_link_libraries(WEBwarden PRIVATE Qt6::Widgets)

qt6_add_executable(window_test window_test.cpp ${window_sources})
target_link_libraries(window_test PRIVATE Qt6::Widgets)

qt6_add_executable(session_test session_test.cpp session.cpp)
target_link_libraries(session_test PRIVATE Qt6::Core)

if(WIN32)
    set_property(TARGET WEBwarden PROPERTY QT_WINDOWS_APP_PROJECT_IDENTIFIER WEBwarden.Desktop)
    set_property(TARGET window_test PROPERTY QT_WINDOWS_APP_PROJECT_IDENTIFIER WEBwarden.WindowTest)
    set_property(TARGET session_test PROPERTY QT_WINDOWS_APP_PROJECT_IDENTIFIER WEBwarden.SessionTest)
    set_property(TARGET WEBwarden window_test session_test PROPERTY QT_WINDOWS_APP_PROJECT_EXECUTION_LEVEL asInvoker)
endif()
