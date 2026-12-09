# payments.charge と同じ名前の関数
def charge(order):
    return -order.total()
