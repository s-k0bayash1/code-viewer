class Model:
    def save(self):
        return "saved"


class Order(Model):
    def __init__(self, items, discount=0):
        self.items = items
        self.discount = discount

    def total(self):
        subtotal = sum(price for _, price in self.items)
        return subtotal - self.discount

    def save(self):
        return "order " + super().save()
