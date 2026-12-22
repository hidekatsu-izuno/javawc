package demo;

import java.awt.*;
import javax.accessibility.*;

public class BrowserActions {
    private final Label status = new Label("Waiting");
    private final Checkbox notify = new Checkbox("Notify");
    private final List items = new List(3, true);
    private final Scrollbar level = new Scrollbar(Scrollbar.HORIZONTAL, 20, 10, 0, 100);
    private final Button apply = new Button("Apply");
    private int clicks, valueChanges;

    public static void main(String[] args) { new BrowserActions().open(); }

    private void open() {
        Frame frame = new Frame("Accessible actions");
        frame.setLayout(new GridLayout(3, 2, 6, 6));
        items.add("One");
        items.add("Two");
        items.add("Three");
        items.getAccessibleContext().setAccessibleName("Options");
        AccessibleContext box = notify.getAccessibleContext();
        if (box.getAccessibleAction().getAccessibleActionCount() != 0 ||
                box.getAccessibleAction().doAccessibleAction(0) ||
                box.getAccessibleValue().getCurrentAccessibleValue() != null) throw new AssertionError();
        box.addPropertyChangeListener(e -> {
            if (!AccessibleContext.ACCESSIBLE_STATE_PROPERTY.equals(e.getPropertyName())) return;
            boolean checked = box.getAccessibleStateSet().contains(AccessibleState.CHECKED);
            if ((checked ? e.getNewValue() : e.getOldValue()) != AccessibleState.CHECKED)
                throw new AssertionError();
            status.setText(checked ? "Checked" : "Unchecked");
        });
        AccessibleContext slider = level.getAccessibleContext();
        slider.setAccessibleName("Level");
        slider.addPropertyChangeListener(e -> {
            if (AccessibleContext.ACCESSIBLE_VALUE_PROPERTY.equals(e.getPropertyName())) valueChanges++;
        });
        level.addAdjustmentListener(e -> {
            if (e.getAdjustable() != level || e.getAdjustmentType() != java.awt.event.AdjustmentEvent.TRACK ||
                    e.getValueIsAdjusting() != level.getValueIsAdjusting()) throw new AssertionError();
            status.setText("Adjusted " + e.getValue());
        });
        apply.setActionCommand("apply");
        apply.addActionListener(e -> {
            if (e.getSource() != apply || !"apply".equals(e.getActionCommand())) throw new AssertionError();
            clicks++;
            status.setText("Applied " + clicks);
        });
        Button preset = new Button("Preset");
        preset.addActionListener(e -> preset());
        frame.add(notify);
        frame.add(items);
        frame.add(level);
        frame.add(preset);
        frame.add(apply);
        frame.add(status);
        frame.setSize(480, 300);
        frame.setVisible(true);
    }

    private void preset() {
        AccessibleContext list = items.getAccessibleContext();
        AccessibleSelection selection = list.getAccessibleSelection();
        if (!list.getAccessibleStateSet().contains(AccessibleState.MULTISELECTABLE) ||
                list.getAccessibleChildrenCount() != 3 || list.getAccessibleChild(3) != null)
            throw new AssertionError();
        selection.selectAllAccessibleSelection();
        if (selection.getAccessibleSelectionCount() != 3) throw new AssertionError();
        selection.clearAccessibleSelection();
        selection.addAccessibleSelection(1);
        selection.addAccessibleSelection(2);
        selection.removeAccessibleSelection(1);
        int[] indexes = items.getSelectedIndexes();
        if (indexes.length != 1 || indexes[0] != 2 || !selection.isAccessibleChildSelected(2) ||
                selection.isAccessibleChildSelected(1) || selection.getAccessibleSelection(-1) != null)
            throw new AssertionError();
        indexes[0] = -1;
        if (items.getSelectedIndexes()[0] != 2) throw new AssertionError();
        AccessibleContext item = selection.getAccessibleSelection(0).getAccessibleContext();
        if (item.getAccessibleRole() != AccessibleRole.LIST_ITEM || item.getAccessibleIndexInParent() != 2 ||
                item.getAccessibleParent() != items || !"Three".equals(item.getAccessibleName()) ||
                !item.getAccessibleStateSet().contains(AccessibleState.SELECTED) ||
                selection.getAccessibleSelection(1) != null) throw new AssertionError();

        AccessibleContext slider = level.getAccessibleContext();
        AccessibleValue value = slider.getAccessibleValue();
        level.setValueIsAdjusting(true);
        if (!slider.getAccessibleStateSet().contains(AccessibleState.BUSY) ||
                !slider.getAccessibleStateSet().contains(AccessibleState.HORIZONTAL)) throw new AssertionError();
        level.setValueIsAdjusting(false);
        int before = valueChanges;
        boolean changed = level.getValue() != 90;
        if (value.getMinimumAccessibleValue().intValue() != 0 || value.getMaximumAccessibleValue().intValue() != 100 ||
                value.setCurrentAccessibleValue(null) || value.setCurrentAccessibleValue(Long.valueOf(10)) ||
                !value.setCurrentAccessibleValue(Integer.valueOf(100)) || value.getCurrentAccessibleValue().intValue() != 90 ||
                valueChanges != before + (changed ? 1 : 0)) throw new AssertionError();

        AccessibleAction action = apply.getAccessibleContext().getAccessibleAction();
        int old = clicks;
        if (action.getAccessibleActionCount() != 1 || !"click".equals(action.getAccessibleActionDescription(0)) ||
                action.getAccessibleActionDescription(1) != null || action.doAccessibleAction(-1) ||
                !action.doAccessibleAction(0) || old != clicks) throw new AssertionError();
    }
}
