package demo;

import java.awt.*;
import java.awt.event.ActionListener;
import java.awt.event.HierarchyBoundsAdapter;
import java.awt.event.HierarchyEvent;
import java.awt.event.HierarchyListener;
import javax.accessibility.*;

public class BrowserActions {
    private final Label status = new Label("Waiting");
    private final Checkbox notify = new Checkbox("Notify");
    private final List items = new List(3, true);
    private final Scrollbar level = new Scrollbar(Scrollbar.HORIZONTAL, 20, 10, 0, 100);
    private static class ApplyButton extends Button {
        int processed;
        ApplyButton() { super("Apply"); }
        protected void processActionEvent(java.awt.event.ActionEvent e) {
            processed++;
            super.processActionEvent(e);
        }
    }
    private static class ActionsFrame extends Frame {
        int opens;
        ActionsFrame() {
            super("Accessible actions");
            enableEvents(AWTEvent.WINDOW_EVENT_MASK);
        }
        protected void processWindowEvent(java.awt.event.WindowEvent e) {
            if (e.getID() == java.awt.event.WindowEvent.WINDOW_OPENED) opens++;
            super.processWindowEvent(e);
        }
    }
    private final ApplyButton apply = new ApplyButton();
    private int clicks, valueChanges, parentChanges, resizes, peerChanges, showingChanges;

    public static void main(String[] args) { new BrowserActions().open(); }

    private void open() {
        ActionsFrame frame = new ActionsFrame();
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
        ActionListener count = e -> {
            if (e.getSource() != apply || !"apply".equals(e.getActionCommand())) throw new AssertionError();
            if (apply.processed != ++clicks) throw new AssertionError();
        };
        ActionListener display = e -> status.setText("Applied " + clicks);
        ActionListener combined = AWTEventMulticaster.add(count, display);
        if (AWTEventMulticaster.getListeners(combined, ActionListener.class)[1] != display ||
                AWTEventMulticaster.remove(combined, count) != display) throw new AssertionError();
        apply.addActionListener(combined);
        Button preset = new Button("Preset");
        preset.addActionListener(e -> preset());
        frame.add(notify);
        frame.add(items);
        frame.add(level);
        frame.add(preset);
        HierarchyListener parent = e -> {
            if ((e.getChangeFlags() & HierarchyEvent.PARENT_CHANGED) != 0
                    && e.getChangedParent() == frame && e.getChanged() == apply) parentChanges++;
        };
        HierarchyBoundsAdapter resize = new HierarchyBoundsAdapter() {
            public void ancestorResized(HierarchyEvent e) {
                if (e.getComponent() == apply && e.getChanged() == frame) resizes++;
            }
        };
        apply.addHierarchyListener(parent);
        apply.addHierarchyBoundsListener(resize);
        if (apply.getListeners(HierarchyListener.class)[0] != parent ||
                apply.getListeners(ActionListener.class).length != apply.getActionListeners().length)
            throw new AssertionError();
        frame.add(apply);
        frame.add(status);
        frame.setSize(480, 300);
        if (parentChanges != 1 || resizes != 1) throw new AssertionError();
        apply.removeHierarchyListener(parent);
        apply.removeHierarchyBoundsListener(resize);
        apply.addHierarchyListener(e -> {
            if (e.getChangeFlags() == HierarchyEvent.DISPLAYABILITY_CHANGED
                    && e.getChanged() == apply && e.getChangedParent() == frame
                    && apply.isDisplayable() && !apply.isShowing()) peerChanges++;
            if (e.getChangeFlags() == HierarchyEvent.SHOWING_CHANGED
                    && e.getChanged() == frame && apply.isShowing() == frame.isVisible()) showingChanges++;
        });
        frame.setVisible(true);
        frame.setVisible(false);
        frame.setVisible(false);
        frame.setVisible(true);
        if (frame.opens != 1 || apply.isLightweight() || frame.isLightweight() || peerChanges != 1 || showingChanges != 3) throw new AssertionError();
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
