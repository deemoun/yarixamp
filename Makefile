.PHONY: all build run release run-release test clean dmg
all: build
build release run run-release test clean dmg:
	@./build.sh $@
