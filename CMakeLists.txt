# SPDX-FileCopyrightText: 2026 Project authors
# SPDX-License-Identifier: GPL-3.0-or-later
cmake_minimum_required(VERSION 3.24)
project(installer VERSION 26.12.8 LANGUAGES C CXX)
if(PROJECT_IS_TOP_LEVEL)
    set(PLATFORM_CASTI "services;language")
    include(cmake/parts.cmake)
    parts(platform design)
    enable_testing()
endif()

# SPDX-FileCopyrightText: 2026 Leven OS contributors
# SPDX-License-Identifier: GPL-3.0-or-later
# System installer from USB; the window is unprivileged, only the Rust helper touches disks
set(rust ${CMAKE_CURRENT_BINARY_DIR}/rust)
set(goal ${CMAKE_BINARY_DIR}/leven-installer-helper)
file(GLOB sources CONFIGURE_DEPENDS helper/src/*.rs)
set(cargo ${CMAKE_COMMAND} -E env CARGO_TERM_COLOR=never ${CARGO})
set(options --release --quiet --locked --manifest-path ${CMAKE_CURRENT_SOURCE_DIR}/helper/Cargo.toml --target-dir ${rust})
add_custom_command(OUTPUT ${goal}
    COMMAND ${cargo} build ${options}
    COMMAND ${CMAKE_COMMAND} -E copy ${rust}/release/leven-installer-helper ${goal}
    DEPENDS ${sources} helper/Cargo.toml helper/Cargo.lock COMMENT "Rust leven-installer-helper" VERBATIM)
add_custom_target(installer-helper ALL DEPENDS ${goal})
add_test(NAME installer COMMAND ${cargo} test ${options})
install(PROGRAMS ${goal} DESTINATION lib/leven-installer)
# Run by greetd on the live system: setup first, then the desktop
set(BIN ${KDE_INSTALL_FULL_BINDIR})
configure_file(session/leven-setup-session.in ${CMAKE_CURRENT_BINARY_DIR}/leven-setup-session @ONLY)
install(PROGRAMS ${CMAKE_CURRENT_BINARY_DIR}/leven-setup-session DESTINATION lib/leven-installer)
configure_file(installer.policy.in ${CMAKE_CURRENT_BINARY_DIR}/${PROJECT_ID}.installer.policy @ONLY)
install(FILES ${CMAKE_CURRENT_BINARY_DIR}/${PROJECT_ID}.installer.policy DESTINATION share/polkit-1/actions)

apps(installer InstallerApp
    FILES src/main.cpp src/installer.cpp src/installer.h
    QML qml/Main.qml qml/Setup.qml qml/Stage.qml qml/Welcome.qml qml/Wizard.qml qml/Steps.qml qml/Result.qml qml/LanguageAndKeyboard.qml qml/Destination.qml qml/Who.qml qml/Summary.qml qml/Progress.qml
    LIBRARIES services language KF6::ConfigCore)
