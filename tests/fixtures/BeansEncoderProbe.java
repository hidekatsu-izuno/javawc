import java.beans.DefaultPersistenceDelegate;
import java.beans.Encoder;
import java.beans.ExceptionListener;
import java.beans.Expression;
import java.beans.PersistenceDelegate;
import java.beans.Statement;

public class BeansEncoderProbe {
    public static class Node {
        private String name;
        private Node next;
        public Node() {}
        public Node(String name) { this.name = name; }
        public String getName() { return name; }
        public void setName(String name) { this.name = name; }
        public Node getNext() { return next; }
        public void setNext(Node next) { this.next = next; }
    }

    public static class Copy extends Encoder {
        public Object copy(Object value) {
            writeObject(value);
            return get(value);
        }
    }

    public static class Delegate extends PersistenceDelegate {
        protected Expression instantiate(Object obj, Encoder out) {
            return new Expression(obj, Node.class, "new", new Object[] {((Node)obj).getName()});
        }
    }

    public static void main(String[] args) {
        Copy encoder = new Copy();
        ExceptionListener listener = ex -> System.out.println("caught");
        System.out.println(encoder.getExceptionListener() != null);
        encoder.setExceptionListener(listener);
        System.out.println(encoder.getExceptionListener() == listener);
        Node node = new Node("first");
        node.setNext(node);
        Node copy = (Node)encoder.copy(node);
        System.out.println(copy.getName() + ":" + (copy != node) + ":" + (copy == copy.getNext()));
        System.out.println(copy == encoder.get(node));
        encoder.writeStatement(new Statement(node, "setName", new Object[] {"second"}));
        System.out.println(copy.getName() + ":" + node.getName());
        encoder.writeStatement(new Statement(node, "missing", null));
        System.out.println(encoder.remove(node) == copy);
        System.out.println(encoder.get(node) == null);
        PersistenceDelegate delegate = new Delegate();
        encoder.setPersistenceDelegate(Node.class, delegate);
        System.out.println(encoder.getPersistenceDelegate(Node.class) == delegate);
        System.out.println(((Node)encoder.copy(node)).getName());
        encoder.remove(node);
        encoder.setPersistenceDelegate(Node.class, new DefaultPersistenceDelegate(new String[] {"name"}));
        Node named = (Node)encoder.copy(node);
        System.out.println(named.getName() + ":" + (named == named.getNext()));
    }
}
