# Build the macOS menu-bar app with Command Line Tools. Xcode is not required.

APP=build/Airborne.app
SRC=Sources

.PHONY: app clean

app:
	mkdir -p $(APP)/Contents/MacOS
	swiftc -O -o $(APP)/Contents/MacOS/Airborne $(SRC)/Theme.swift $(SRC)/Protocol.swift $(SRC)/Keshav.swift $(SRC)/Pause.swift $(SRC)/Link.swift $(SRC)/Loop.swift $(SRC)/main.swift
	cp Info.plist $(APP)/Contents/Info.plist

clean:
	rm -rf build
