# Optional local test lab for capturing REAL upstream CLI outputs
# (zero host pollution, survives restarts, no cloud credentials, zero mocks).
FROM debian:bookworm-slim

ENV DEBIAN_FRONTEND=noninteractive

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl jq git \
    gcc libc6-dev make cmake ninja-build \
    golang-go \
    maven \
    python3 python3-pip \
    unzip \
    && rm -rf /var/lib/apt/lists/*

# OpenTofu (uses local/null providers only — zero cloud creds needed)
ARG TOFU_VERSION=1.9.0
RUN curl -fsSL "https://github.com/opentofu/opentofu/releases/download/v${TOFU_VERSION}/tofu_${TOFU_VERSION}_linux_amd64.tar.gz" \
    | tar -xz -C /usr/local/bin tofu

# golangci-lint
ARG GOLANGCI_VERSION=1.64.5
RUN curl -fsSL "https://github.com/golangci/golangci-lint/releases/download/v${GOLANGCI_VERSION}/golangci-lint-${GOLANGCI_VERSION}-linux-amd64.tar.gz" \
    | tar -xz --strip-components=1 -C /usr/local/bin "golangci-lint-${GOLANGCI_VERSION}-linux-amd64/golangci-lint"

# Python lint/type/test tools
RUN pip3 install --break-system-packages --no-cache-dir pytest ruff mypy

WORKDIR /lab

# --- Go / golangci-lint fixture (real repeated errcheck + unused findings) ---
RUN mkdir -p /lab/golint \
    && printf 'module example.com/golint\n\ngo 1.22\n' > /lab/golint/go.mod \
    && cat > /lab/golint/app.go <<'EOF'
package golint

import "os"

func Run() {
	os.Setenv("A", "1")
	os.Setenv("B", "2")
	os.Setenv("C", "3")
	os.Setenv("D", "4")
	deadOne := 1
	deadTwo := 2
	_ = deadOne
	_ = deadTwo
}

func unusedHelper() int {
	return 42
}
EOF

# --- OpenTofu fixture (local_file + null_resource, no cloud creds) ---
RUN mkdir -p /lab/tf && cat > /lab/tf/main.tf <<'EOF'
terraform {
  required_providers {
    local = {
      source  = "hashicorp/local"
      version = "~> 2.5"
    }
    null = {
      source  = "hashicorp/null"
      version = "~> 3.2"
    }
  }
}

resource "local_file" "config" {
  content  = "env = prod\nregion = us-east-1\n"
  filename = "/tmp/tf-config.txt"
}

resource "null_resource" "deploy" {
  triggers = {
    version = "1.0.0"
  }
}
EOF
RUN cd /lab/tf && tofu init -no-color >/dev/null

# --- C/C++ fixture (CMake + Ninja + CTest with repeated GCC warnings and 1 failure) ---
RUN mkdir -p /lab/cpp \
    && printf '#include <stdio.h>\nint main(void) { int u1=1, u2=2, u3=3; printf("ok\\n"); return 0; }\n' > /lab/cpp/ok.c \
    && printf '#include <stdio.h>\nint main(void) { printf("assertion failed: expected 42 got 7\\n"); return 1; }\n' > /lab/cpp/fail.c \
    && python3 -c 'from pathlib import Path; lines = ["cmake_minimum_required(VERSION 3.16)\nproject(cppbench C)\nenable_testing()\nadd_executable(ok_bin ok.c)\nadd_executable(fail_bin fail.c)\n"]; lines += [f"add_test(NAME pass_{i} COMMAND ok_bin)\n" for i in range(1, 26)]; lines.append("add_test(NAME fail_case COMMAND fail_bin)\n"); Path("/lab/cpp/CMakeLists.txt").write_text("".join(lines))' \
    && cmake -S /lab/cpp -B /lab/cpp/build -G Ninja -DCMAKE_C_FLAGS="-Wall" >/dev/null

# --- Python fixture (ruff check, ruff format --check, mypy, pytest) ---
RUN mkdir -p /lab/py && cat > /lab/py/app.py <<'EOF'
import os
import sys
import json

def greet(name: str) -> int:
    x = 1
    y = 2
    if name == None:
        return "bad"
    return name
EOF

COPY capture.sh /usr/local/bin/tokrim-capture
RUN chmod +x /usr/local/bin/tokrim-capture

CMD ["bash"]
