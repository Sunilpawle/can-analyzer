#include "dbc_parser.h"
#include <fstream>
#include <sstream>
#include <regex>
#include <cstring>

bool DbcParser::loadFile(const std::string& path) {
    std::ifstream file(path);
    if (!file.is_open()) return false;

    messages_.clear();
    DbcMessage* current = nullptr;
    std::string line;

    while (std::getline(file, line)) {
        // Trim whitespace
        auto start = line.find_first_not_of(" \t");
        if (start != std::string::npos) line = line.substr(start);

        if (line.substr(0, 3) == "BO_") {
            // New message: BO_ 291 EngineData: 8 ECU
            std::istringstream ss(line);
            std::string tag, name;
            uint32_t id; int dlc;
            ss >> tag >> id >> name >> dlc;
            name.pop_back(); // Remove trailing ':'

            DbcMessage msg;
            msg.id   = id;
            msg.name = name;
            msg.dlc  = dlc;
            messages_[id] = msg;
            current = &messages_[id];

        } else if (line.substr(0, 3) == "SG_" && current) {
            current->signals.push_back(parseSignalLine(line));
        }
    }
    return !messages_.empty();
}

DbcSignal DbcParser::parseSignalLine(const std::string& line) {
    DbcSignal sig{};

    // Step 1: Signal name extract karo
    // Format: SG_ RPM : 0|16@1+ (0.25,0) [0|16383] "rpm" Dashboard
    std::istringstream ss(line);
    std::string tag, name, colon, bit_info, factor_info, range_info, unit;

    ss >> tag >> name >> colon >> bit_info >> factor_info >> range_info >> unit;

    if (tag != "SG_") return sig;

    sig.name = name;

    // Step 2: bit_info parse karo  → "0|16@1+"
    // Format: startbit | length @ byteorder sign
    size_t pipe = bit_info.find('|');
    size_t at   = bit_info.find('@');
    if (pipe == std::string::npos || at == std::string::npos) return sig;

    sig.start_bit  = std::stoi(bit_info.substr(0, pipe));
    sig.bit_length = std::stoi(bit_info.substr(pipe + 1, at - pipe - 1));

    char byte_order = bit_info[at + 1];  // '1' = little endian
    char sign_char  = bit_info[at + 2];  // '+' or '-'
    sig.little_endian = (byte_order == '1');
    sig.is_signed     = (sign_char  == '-');

    // Step 3: factor_info parse karo → "(0.25,0)"
    // Remove parentheses
    std::string fi = factor_info;
    fi.erase(std::remove(fi.begin(), fi.end(), '('), fi.end());
    fi.erase(std::remove(fi.begin(), fi.end(), ')'), fi.end());
    size_t comma = fi.find(',');
    if (comma != std::string::npos) {
        sig.factor = std::stod(fi.substr(0, comma));
        sig.offset = std::stod(fi.substr(comma + 1));
    }

    // Step 4: range_info parse karo → "[0|16383]"
    std::string ri = range_info;
    ri.erase(std::remove(ri.begin(), ri.end(), '['), ri.end());
    ri.erase(std::remove(ri.begin(), ri.end(), ']'), ri.end());
    size_t rpipe = ri.find('|');
    if (rpipe != std::string::npos) {
        sig.min_val = std::stod(ri.substr(0, rpipe));
        sig.max_val = std::stod(ri.substr(rpipe + 1));
    }

    // Step 5: unit parse karo → "rpm" (quotes remove karo)
    sig.unit = unit;
    sig.unit.erase(std::remove(sig.unit.begin(), sig.unit.end(), '"'), sig.unit.end());

    return sig;
}

int64_t DbcParser::extractRaw(const uint8_t* data,
                               int start, int len,
                               bool little_endian, bool is_signed) const {
    uint64_t raw = 0;

    if (little_endian) {
        for (int i = 0; i < len; i++) {
            int pos = start + i;
            if ((data[pos / 8] >> (pos % 8)) & 1)
                raw |= (1ULL << i);
        }
    } else {
        // Motorola (MSB first)
        for (int i = 0; i < len; i++) {
            int pos = start - i;
            if (pos < 0) break;
            if ((data[pos / 8] >> (pos % 8)) & 1)
                raw |= (1ULL << (len - 1 - i));
        }
    }

    // Signed extension
    if (is_signed && (raw >> (len - 1)) & 1) {
        raw |= ~((1ULL << len) - 1);   // Sign extend
    }
    return (int64_t)raw;
}

const DbcMessage* DbcParser::findMessage(uint32_t id) const {
    auto it = messages_.find(id);
    return (it != messages_.end()) ? &it->second : nullptr;
}

std::map<std::string, double> DbcParser::decodeFrame(const CanFrame& f) const {
    std::map<std::string, double> result;
    const DbcMessage* msg = findMessage(f.id);
    if (!msg) return result;

    for (const auto& sig : msg->signals) {
        int64_t raw = extractRaw(f.data, sig.start_bit, sig.bit_length,
                                  sig.little_endian, sig.is_signed);
        // DBC formula: physical = raw * factor + offset
        result[sig.name] = raw * sig.factor + sig.offset;
    }
    return result;
}
    