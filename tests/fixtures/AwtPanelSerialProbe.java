import java.awt.*;
import java.awt.event.*;
import java.io.*;

public class AwtPanelSerialProbe {
    static final class Root extends Panel {
        private static final long serialVersionUID = 1L;
        Root() { super(new BorderLayout(7, 4)); }
        public Component[] getComponents() { throw new AssertionError("virtual getComponents"); }
    }

    static final class Watch implements ContainerListener, Serializable {
        private static final long serialVersionUID = 1L;
        int added, removed;
        public void componentAdded(ContainerEvent event) { added++; }
        public void componentRemoved(ContainerEvent event) { removed++; }
    }

    static void write(ObjectOutputStream out) throws Exception {
        Root root = new Root();
        root.setSize(145, 90);
        root.setMaximumSize(new Dimension(200, 180));
        root.setFocusCycleRoot(true);
        DefaultFocusTraversalPolicy policy = new DefaultFocusTraversalPolicy();
        policy.setImplicitDownCycleTraversal(false);
        root.setFocusTraversalPolicy(policy);
        Container row = new Container();
        row.setLayout(new GridLayout(1, 2, 3, 0));
        row.setFocusTraversalPolicyProvider(true);
        row.setFocusTraversalPolicy(policy);
        Canvas first = new Canvas(), second = new Canvas();
        row.add(second);
        row.add(first, 0);
        Canvas edge = new Canvas();
        edge.setPreferredSize(new Dimension(18, 14));
        root.add(edge, BorderLayout.NORTH);
        root.add(row, BorderLayout.CENTER);
        Watch shared = new Watch();
        row.addContainerListener(shared);
        root.addContainerListener(shared);
        out.writeObject(root);
        out.writeObject(row);
        out.writeObject(first);
        out.writeObject(second);
        out.writeObject(edge);
        out.writeObject(policy);
        out.writeObject(shared);
        out.writeObject(new Panel(null));
        out.writeObject(new Panel());
    }

    static void read(ObjectInputStream in) throws Exception {
        Root root = (Root) in.readObject();
        Container row = (Container) in.readObject();
        Canvas first = (Canvas) in.readObject(), second = (Canvas) in.readObject();
        Canvas edge = (Canvas) in.readObject();
        DefaultFocusTraversalPolicy policy = (DefaultFocusTraversalPolicy) in.readObject();
        Watch shared = (Watch) in.readObject();
        Panel empty = (Panel) in.readObject();
        Panel flow = (Panel) in.readObject();
        if (root.getComponentCount() != 2 || root.getComponent(0) != edge || root.getComponent(1) != row
                || root.getParent() != null || edge.getParent() != root || row.getParent() != root
                || first.getParent() != row || second.getParent() != row || !root.isAncestorOf(first)
                || row.getComponentZOrder(second) != 1 || row.getComponents()[0] != first)
            throw new AssertionError("child links");
        BorderLayout layout = (BorderLayout) root.getLayout();
        if (layout.getLayoutComponent(BorderLayout.CENTER) != row || layout.getLayoutComponent(BorderLayout.NORTH) != edge
                || !root.getMaximumSize().equals(new Dimension(200, 180)) || !(row.getLayout() instanceof GridLayout))
            throw new AssertionError("layout");
        if (!root.isFocusCycleRoot() || !row.isFocusTraversalPolicyProvider()
                || root.getFocusTraversalPolicy() != policy || row.getFocusTraversalPolicy() != policy
                || policy.getImplicitDownCycleTraversal())
            throw new AssertionError("focus");
        if (root.getContainerListeners()[0] != shared || row.getContainerListeners()[0] != shared
                || shared.added != 0 || shared.removed != 0)
            throw new AssertionError("unexpected notifications");
        if (empty.getLayout() != null || empty.getComponentCount() != 0
                || !(flow.getLayout() instanceof FlowLayout) || flow.getComponentCount() != 0)
            throw new AssertionError("empty");
        row.setSize(145, 72);
        row.doLayout();
        System.out.println(first.getWidth() + " " + second.getX());
        row.remove(first);
        row.add(first);
        if (first.getParent() != row || row.getComponent(1) != first || row.getComponent(0) != second
                || shared.added != 1 || shared.removed != 1)
            throw new AssertionError("mutated tree");
        root.removeAll();
        if (row.getParent() != null || edge.getParent() != null || shared.removed != 3)
            throw new AssertionError("removed");
    }

    public static void main(String[] args) throws Exception {
        if ("write".equals(args[0])) {
            try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(args[1]))) {
                write(out);
            }
        } else {
            try (ObjectInputStream in = new ObjectInputStream(new FileInputStream(args[1]))) {
                read(in);
            }
        }
    }
}
