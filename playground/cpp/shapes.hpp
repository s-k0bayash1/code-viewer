#pragma once

namespace shapes {

class Square {
public:
    explicit Square(int side) : side_(side) {}
    int area() const { return side_ * side_; }

private:
    int side_;
};

}  // namespace shapes
