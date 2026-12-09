package com.example.shop;

import com.example.util.Money;
import java.util.ArrayList;
import java.util.List;

public class Cart {
    private final List<String> names = new ArrayList<>();

    public void add(String name, Money price) {
        names.add(name + " " + price);
    }

    public List<String> items() {
        return names;
    }
}
