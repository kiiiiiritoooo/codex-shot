// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once

#include "codexclient.h"

namespace snow_shot::codex::antigravity {
[[nodiscard]] Client::Projects projects(const QString& root);
[[nodiscard]] Client::Conversations conversations(const QString& root, const Project& project);
[[nodiscard]] Error validate(const QString& root, const Submission& job);
[[nodiscard]] Client::Delivery send(const QString& app, const QString& root, const Submission& job,
                                    Dispatch& dispatch);
[[nodiscard]] bool open(const QString& threadId);
[[nodiscard]] QString projectLabel(const Project& project);
} // namespace snow_shot::codex::antigravity
