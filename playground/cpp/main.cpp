#include <vector>
#include "shapes.hpp"

int main() {
    std::vector<int> sizes{1, 2, 3};
    int total = 0;
    for (const auto &size : sizes) total += size;
    auto twice = [](int factor) { return factor * 2; };
    shapes::Square square(total);
    return square.area() + twice(total);
}
