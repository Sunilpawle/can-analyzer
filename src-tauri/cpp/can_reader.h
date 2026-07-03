#pragma once
#include <cstdint>
#include <functional>
#include <string>
#include <thread>
#include <atomic>

struct CanFrame {
    uint32_t id;
    uint8_t  dlc;
    uint8_t  data[8];
    double   timestamp_ms;
};

// Callback: har frame pe call hoga
using FrameCallback = std::function<void(const CanFrame&)>;

class CanReader {
public:
    explicit CanReader(const std::string& iface);
    ~CanReader();

    bool start(FrameCallback cb);
    void stop();
    bool isRunning() const { return running_; }

private:
    std::string      iface_;
    int              sock_fd_ = -1;
    std::atomic_bool running_{false};
    std::thread      thread_;

    void readLoop(FrameCallback cb);
};