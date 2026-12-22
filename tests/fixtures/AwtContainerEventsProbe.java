import java.awt.*;
import java.awt.event.*;

public class AwtContainerEventsProbe extends ContainerAdapter {
    final Panel root = new Panel(), left = new Panel(), right = new Panel();
    final Canvas a = new Canvas(), b = new Canvas(), c = new Canvas();

    public static void main(String[] args) { new AwtContainerEventsProbe().test(); }

    String name(Component child) { return child == a ? "a" : child == b ? "b" : "c"; }
    public void componentAdded(ContainerEvent e) { check(e, 300); }
    public void componentRemoved(ContainerEvent e) { check(e, 301); }
    void check(ContainerEvent e, int id) {
        Container parent = e.getContainer();
        if (e.getID() != id || parent != e.getSource() || e.getComponent() != parent ||
                e.getChild().getParent() != (id == 300 ? parent : null)) throw new AssertionError();
        System.out.println((parent == left ? "left" : "right") + " " + id + " " +
            name(e.getChild()) + " " + parent.getComponentCount());
    }
    void test() {
        root.add(left);
        root.add(right);
        left.addContainerListener(this);
        right.addContainerListener(this);
        left.add(b);
        left.add(a, 0);
        left.add(c, null, 1);
        Component[] snapshot = left.getComponents();
        for (Component child : snapshot)
            System.out.println(name(child) + " " + left.getComponentZOrder(child));
        System.out.println(root.isAncestorOf(c));
        System.out.println(left.isAncestorOf(left));
        right.add(a);
        System.out.println(left.getComponentZOrder(a));
        right.getContainerListeners()[0] = null;
        right.removeAll();
        right.removeContainerListener(this);
        right.add(a);
        left.add(b, 0);
        left.removeAll();
        System.out.println(left.getComponents().length);
        System.out.println(snapshot.length);
        try { left.add(root); throw new AssertionError(); } catch (IllegalArgumentException expected) {}
        try { left.add(c, 8); throw new AssertionError(); } catch (IllegalArgumentException expected) {}
    }
}
