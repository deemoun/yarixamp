# YarixAmp Makefile
.PHONY: all build run release run-release swift clean dmg help

all: build

build release:
	@./scripts/build_desktop.sh

run run-release:
	@./run.sh

swift:
	@./build.sh release

clean:
	@./build.sh clean

dmg:
	@./build.sh dmg

help:
	@echo "build/release  Build the Rust desktop for this Mac"
	@echo "run/run-release  Build and run the Rust desktop"
	@echo "swift/dmg  Build the Swift fallback or its disk image"
	@echo "clean  Remove DerivedData and build outputs"
