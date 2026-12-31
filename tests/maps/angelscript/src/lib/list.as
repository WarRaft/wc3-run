// A list with handles to its own kind: objects in a ring.
class Node {
    int n;
    Node@ next;
    Node(int n) { this.n = n; }
}

namespace Rings {
    Node@ make(int count) {
        Node@ first = Node(0), last = first;
        for (int i = 1; i < count; i++) {
            @last.next = Node(i);
            @last = last.next;
        }
        @last.next = first;
        return first;
    }
    int sum(Node@ first) {
        int s = first.n;
        for (Node@ at = first.next; at !is first; @at = at.next) s += at.n;
        return s;
    }
}
