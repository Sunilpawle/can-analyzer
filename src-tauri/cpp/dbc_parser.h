#pragma once
#include "can_reader.h"
#include <map>
#include <string>
#include <vector>

struct DbcSignal {
    std::string name;
    int    start_bit;
    int    bit_length;
    bool   little_endian;   // true = Intel (@1+), false = Motorola (@0+)
    bool   is_signed;
    double factor;
    double offset;
    double min_val, max_val;
    std::string unit;
};

struct DbcMessage {
    uint32_t    id;
    std::string name;
    uint8_t     dlc;
    std::vector<DbcSignal> signals;
};

class DbcParser {
public:
    bool loadFile(const std::string& path);

    // CAN ID se message dhundho
    const DbcMessage* findMessage(uint32_t id) const;

    // Frame ke saare signals decode karo → name:value map
    std::map<std::string, double> decodeFrame(const CanFrame& f) const;

    const std::map<uint32_t, DbcMessage>& allMessages() const {
        return messages_;
    }

private:
    std::map<uint32_t, DbcMessage> messages_;

    void   parseLine(const std::string& line, DbcMessage* current);
    DbcSignal parseSignalLine(const std::string& line);

    // Bit extraction (Intel + Motorola dono support)
    int64_t extractRaw(const uint8_t* data,
                       int start, int len,
                       bool little_endian, bool is_signed) const;
};