#include "can_reader.h"

#include <linux/can.h>
#include <linux/can/raw.h>
#include <net/if.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <unistd.h>

#include <chrono>
#include <cstring>
#include <stdexcept>

CanReader::CanReader(const std::string& iface) : iface_(iface) {}

CanReader::~CanReader() { stop(); }

bool CanReader::start(FrameCallback cb) {
    // 1. Raw CAN socket open karo
    sock_fd_ = socket(PF_CAN, SOCK_RAW, CAN_RAW);
    if (sock_fd_ < 0) return false;

    // 2. Interface index lo
    struct ifreq ifr{};
    std::strncpy(ifr.ifr_name, iface_.c_str(), IFNAMSIZ - 1);
    if (ioctl(sock_fd_, SIOCGIFINDEX, &ifr) < 0) {
        close(sock_fd_);
        return false;
    }

    // 3. Bind karo
    struct sockaddr_can addr{};
    addr.can_family  = AF_CAN;
    addr.can_ifindex = ifr.ifr_ifindex;
    if (bind(sock_fd_, (struct sockaddr*)&addr, sizeof(addr)) < 0) {
        close(sock_fd_);
        return false;
    }

    // 4. Background thread start karo
    running_ = true;
    thread_  = std::thread(&CanReader::readLoop, this, std::move(cb));
    return true;
}

void CanReader::readLoop(FrameCallback cb) {
    struct can_frame raw{};

    while (running_) {
        int n = read(sock_fd_, &raw, sizeof(raw));
        if (n <= 0) break;

        // Timestamp (milliseconds since epoch)
        auto now = std::chrono::system_clock::now().time_since_epoch();
        double ts = std::chrono::duration<double, std::milli>(now).count();

        CanFrame frame{};
        frame.id           = raw.can_id & CAN_SFF_MASK;
        frame.dlc          = raw.can_dlc;
        frame.timestamp_ms = ts;
        std::memcpy(frame.data, raw.data, 8);

        cb(frame);   // Rust callback ko frame do
    }
}

void CanReader::stop() {
    running_ = false;
    if (sock_fd_ >= 0) {
        close(sock_fd_);
        sock_fd_ = -1;
    }
    if (thread_.joinable()) thread_.join();
}