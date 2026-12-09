from .models import Order as PlacedOrder
from . import payments


def place(items, coupon=None):
    order = PlacedOrder(items, discount=coupon or 0)
    with open("orders.log", "a") as log:
        log.write(str(order.total()))
    return payments.charge(order)
