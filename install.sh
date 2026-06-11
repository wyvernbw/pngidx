#!/bin/bash

cargo +nightly install --path . -Z build-std=std,panic_abort -Z build-std-features=optimize_for_size
