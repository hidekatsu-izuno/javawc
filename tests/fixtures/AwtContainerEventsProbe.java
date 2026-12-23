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
        left.setSize(100, 100);
        for (Component child : snapshot) child.setBounds(0, 0, 40, 40);
        c.addHierarchyListener(e -> System.out.println("order " + e.getChangeFlags() + " "
                + (e.getChanged() == c) + " " + (e.getChangedParent() == left)));
        left.setComponentZOrder(c, 0);
        left.setComponentZOrder(c, 0);
        System.out.println(left.getComponentAt(4, 4) == c && left.getComponent(0) == c
                && c.getAccessibleContext().getAccessibleIndexInParent() == 0);
        left.setComponentZOrder(c, 2);
        System.out.println(left.getComponentAt(4, 4) == a && left.getComponent(2) == c
                && left.countComponents() == 3 && left.getComponentZOrder(b) == 1);
        try { left.setComponentZOrder(c, 3); throw new AssertionError(); }
        catch (IllegalArgumentException expected) {}
        try { left.setComponentZOrder(c, -1); throw new AssertionError(); }
        catch (IllegalArgumentException expected) {}
        try { left.setComponentZOrder(root, 0); throw new AssertionError(); }
        catch (IllegalArgumentException expected) {}
        try { left.setComponentZOrder(null, 0); throw new AssertionError(); }
        catch (NullPointerException expected) {}
        right.setComponentZOrder(a, 0);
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
