# LOCAL=FOLDER: take push-forward's commits from this folder, not from GitHub. For a commit that is not there yet
ifdef LOCAL
ifneq ($(words $(LOCAL)),1)
$(error LOCAL: no spaces in the path)
endif
override LOCAL := $(abspath $(LOCAL))
export LOCAL

export CARGO_NET_GIT_FETCH_WITH_CLI = true
export GIT_CONFIG_COUNT = 1
export GIT_CONFIG_KEY_0 = url.file://$(LOCAL).insteadOf
export GIT_CONFIG_VALUE_0 = https://github.com/keremimo/push-forward

endif

all:
	scripts/build.sh

test:
	cargo test
	cargo clippy --all-targets -- -D warnings

package: all
	rm -rf build/package && mkdir -p build/package/push2
	cp push2 hack.json LICENSE README.md build/package/push2/
	COPYFILE_DISABLE=1 tar -C build/package -czf push2.tar.gz push2
