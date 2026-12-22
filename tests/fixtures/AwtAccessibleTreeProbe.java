import java.awt.*;
import javax.accessibility.*;

public class AwtAccessibleTreeProbe {
    public static void main(String[] args) {
        Panel panel = new Panel();
        Canvas first = new Canvas();
        Canvas second = new Canvas();
        AccessibleContext tree = panel.getAccessibleContext();
        AccessibleContext child = second.getAccessibleContext();
        System.out.println(tree.getAccessibleText() == null && child.getAccessibleText() == null);
        System.out.println(child.getAccessibleAction() == null && child.getAccessibleValue() == null
                && child.getAccessibleSelection() == null);
        try {
            new Button().getAccessibleContext().getAccessibleAction();
            throw new AssertionError();
        } catch (HeadlessException expected) {}
        try {
            new List().getAccessibleContext().getAccessibleSelection();
            throw new AssertionError();
        } catch (HeadlessException expected) {}
        try {
            new Scrollbar().getAccessibleContext().getAccessibleValue();
            throw new AssertionError();
        } catch (HeadlessException expected) {}
        try {
            new MenuBar().getAccessibleContext().getAccessibleSelection();
            throw new AssertionError();
        } catch (HeadlessException expected) {}
        System.out.println(tree == panel.getAccessibleContext());
        System.out.println(tree.getAccessibleRole() == AccessibleRole.PANEL);
        System.out.println(child.getAccessibleRole() == AccessibleRole.CANVAS);
        panel.add(first);
        panel.add(second);
        System.out.println(tree.getAccessibleChildrenCount());
        System.out.println(tree.getAccessibleChild(1) == second);
        System.out.println(tree.getAccessibleChild(-1) == null);
        System.out.println(tree.getAccessibleChild(2) == null);
        System.out.println(child.getAccessibleParent() == panel);
        System.out.println(child.getAccessibleIndexInParent());
        panel.remove(first);
        System.out.println(child.getAccessibleIndexInParent());
        panel.remove(second);
        System.out.println(child.getAccessibleParent() == null);
        System.out.println(child.getAccessibleIndexInParent());
        Panel other = new Panel();
        other.add(second);
        System.out.println(child.getAccessibleParent() == other);
        AccessibleStateSet before = child.getAccessibleStateSet();
        second.setEnabled(false);
        second.setVisible(false);
        System.out.println(before.contains(AccessibleState.ENABLED));
        System.out.println(before.contains(AccessibleState.VISIBLE));
        System.out.println(before.contains(AccessibleState.SHOWING));
        AccessibleStateSet after = child.getAccessibleStateSet();
        System.out.println(after.contains(AccessibleState.ENABLED));
        System.out.println(after.contains(AccessibleState.VISIBLE));
    }
}
