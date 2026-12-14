import java.beans.PropertyChangeListener;
import java.util.*;
import javax.accessibility.*;

public class AccessibilityProbe {
    static final class Widget extends AccessibleContext implements Accessible {
        public AccessibleContext getAccessibleContext() { return this; }
        public AccessibleRole getAccessibleRole() { return AccessibleRole.PUSH_BUTTON; }
        public AccessibleStateSet getAccessibleStateSet() { return new AccessibleStateSet(); }
        public int getAccessibleIndexInParent() { return 0; }
        public int getAccessibleChildrenCount() { return 0; }
        public Accessible getAccessibleChild(int i) { return null; }
        public Locale getLocale() { return Locale.ENGLISH; }
    }
    @SuppressWarnings("deprecation")
    public static void main(String[] args) {
        Widget widget = new Widget();
        System.out.println(widget.getAccessibleRole().toDisplayString(Locale.ENGLISH));
        System.out.println(AccessibleRole.COMBO_BOX.toDisplayString(Locale.JAPANESE));
        System.out.println(widget.getAccessibleRole() == AccessibleRole.PUSH_BUTTON);
        AccessibleStateSet states = new AccessibleStateSet(new AccessibleState[] {
            AccessibleState.ACTIVE, AccessibleState.ENABLED, AccessibleState.ACTIVE
        });
        System.out.println(states.toArray().length);
        System.out.println(states.add(AccessibleState.ACTIVE));
        System.out.println(states.add(AccessibleState.FOCUSED));
        System.out.println(states.contains(AccessibleState.FOCUSED));
        System.out.println(states.remove(AccessibleState.ENABLED));
        System.out.println(states.toString());
        states.clear();
        System.out.println(states.toString() == null);
        AccessibleRelationSet set = widget.getAccessibleRelationSet();
        set.add(new AccessibleRelation(AccessibleRelation.LABEL_FOR, "text"));
        set.add(new AccessibleRelation(AccessibleRelation.LABEL_FOR, new Object[]{"more", "last"}));
        System.out.println(set.size());
        System.out.println(set.contains("missing"));
        AccessibleRelation relation = set.get(AccessibleRelation.LABEL_FOR);
        relation.getTarget()[0] = "changed";
        System.out.println(Arrays.toString(relation.getTarget()));
        System.out.println(set.toArray()[0] == relation);
        System.out.println(set.remove(relation));
        widget.setAccessibleParent(widget);
        System.out.println(widget.getAccessibleParent() == widget);
        PropertyChangeListener listener = event -> System.out.println(
            event.getPropertyName() + "=" + event.getOldValue() + "/" + event.getNewValue());
        widget.addPropertyChangeListener(listener);
        widget.setAccessibleName("ok");
        widget.setAccessibleName("ok");
        widget.setAccessibleDescription("action");
        widget.removePropertyChangeListener(listener);
        widget.setAccessibleName("again");
        System.out.println(widget.getAccessibleName());
        AccessibleTextSequence text = new AccessibleTextSequence(1, 3, "abc");
        System.out.println(text.startIndex + " " + text.endIndex + " " + text.text);
        System.out.println(new AccessibleResourceBundle().getContents().length);
    }
}
