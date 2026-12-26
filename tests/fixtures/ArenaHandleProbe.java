public class ArenaHandleProbe {
    static final class Node {
        final int value;
        final Node next;
        Node(int value, Node next) {
            this.value = value;
            this.next = next;
        }
    }

    interface Factory {
        Node create(int value, Node next);
    }

    public static void main(String[] args) {
        Factory factory = Node::new;
        Node first = factory.create(7, null);
        Node second = new Node(13, first);
        System.out.println(second.value + second.next.value);
        System.out.println(first == second.next);
    }
}
