import java.awt.*;
import java.awt.event.*;
import java.io.*;
import javax.accessibility.*;

public class AwtControlSerialProbe {
    static final class Listener implements ActionListener, ItemListener, AdjustmentListener, Serializable {
        private static final long serialVersionUID = 1L;
        public void adjustmentValueChanged(AdjustmentEvent event) {}
        public void actionPerformed(ActionEvent event) {}
        public void itemStateChanged(ItemEvent event) {}
    }

    static void move(Checkbox a, Checkbox b) {
        CheckboxGroup original = a.getCheckboxGroup(), other = new CheckboxGroup();
        a.setCheckboxGroup(null);
        if (!a.getState() || original.getSelectedCheckbox() != null) throw new AssertionError("leave");
        a.setCheckboxGroup(other);
        b.setState(true);
        if (other.getSelectedCheckbox() != a || original.getSelectedCheckbox() != b)
            throw new AssertionError("join");
        a.setCheckboxGroup(original);
        if (other.getSelectedCheckbox() != null || a.getState() || !b.getState()
                || original.getSelectedCheckbox() != b) throw new AssertionError("conflict");
        a.setState(true);
        if (original.getSelectedCheckbox() != a || !a.getState() || b.getState())
            throw new AssertionError("select");
    }

    static void write(String path) throws Exception {
        Listener listener = new Listener();
        Label label = new Label("status", Label.RIGHT);
        Button button = new Button("confirm");
        button.setActionCommand("accept");
        button.addActionListener(listener);
        button.addActionListener(e -> {});
        CheckboxGroup group = new CheckboxGroup();
        Checkbox a = new Checkbox("A", group, true);
        Checkbox b = new Checkbox("B", false, group);
        b.addItemListener(listener);
        Scrollbar bar = new Scrollbar(Scrollbar.HORIZONTAL, 12, 8, -4, 57);
        bar.setOrientation(Scrollbar.VERTICAL);
        bar.setValueIsAdjusting(true);
        bar.setUnitIncrement(3);
        bar.setBlockIncrement(17);
        bar.addAdjustmentListener(listener);
        move(a, b);
        try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(path))) {
            out.writeObject(label);
            out.writeObject(button);
            out.writeObject(group);
            out.writeObject(a);
            out.writeObject(b);
            out.writeObject(bar);
            out.writeObject(listener);
        }
        Object[] controls = {label, button, a, bar};
        for (int i = 0; i < controls.length; i++) {
            try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(path + i))) {
                out.writeObject(controls[i]);
            }
        }
    }

    static void read(String path) throws Exception {
        try (ObjectInputStream in = new ObjectInputStream(new FileInputStream(path))) {
            Label label = (Label) in.readObject();
            Button button = (Button) in.readObject();
            CheckboxGroup group = (CheckboxGroup) in.readObject();
            Checkbox a = (Checkbox) in.readObject(), b = (Checkbox) in.readObject();
            Scrollbar bar = (Scrollbar) in.readObject();
            Listener listener = (Listener) in.readObject();
            if (!"status".equals(label.getText()) || label.getAlignment() != Label.RIGHT
                    || !"confirm".equals(button.getLabel()) || !"accept".equals(button.getActionCommand())
                    || button.getActionListeners().length != 1 || button.getActionListeners()[0] != listener
                    || b.getItemListeners()[0] != listener || b.getCheckboxGroup() != group
                    || a.getCheckboxGroup() != group || group.getSelectedCheckbox() != a)
                throw new AssertionError("restored controls");
            if (bar.getValueIsAdjusting() || bar.getOrientation() != Scrollbar.VERTICAL
                    || bar.getMinimum() != -4 || bar.getMaximum() != 57 || bar.getVisibleAmount() != 8
                    || bar.getValue() != 12 || bar.getUnitIncrement() != 3 || bar.getBlockIncrement() != 17
                    || bar.getAdjustmentListeners()[0] != listener) throw new AssertionError("restored scrollbar");
            int[] changes = {0};
            bar.getAccessibleContext().addPropertyChangeListener(e -> {
                if (!AccessibleContext.ACCESSIBLE_STATE_PROPERTY.equals(e.getPropertyName())) return;
                boolean vertical = bar.getOrientation() == Scrollbar.VERTICAL;
                if (e.getOldValue() != (vertical ? AccessibleState.HORIZONTAL : AccessibleState.VERTICAL)
                        || e.getNewValue() != (vertical ? AccessibleState.VERTICAL : AccessibleState.HORIZONTAL))
                    throw new AssertionError("orientation change");
                changes[0]++;
            });
            for (int x : new int[]{Scrollbar.HORIZONTAL, Scrollbar.HORIZONTAL, -1, 2, Scrollbar.VERTICAL}) {
                try {
                    bar.setOrientation(x);
                } catch (IllegalArgumentException e) {
                    System.out.println(e.getMessage());
                }
                System.out.println(bar.getOrientation());
            }
            if (changes[0] != 2) throw new AssertionError("orientation event count");
            move(a, b);
            for (int x : new int[]{Label.CENTER, -1, 3, Label.LEFT}) {
                try {
                    label.setAlignment(x);
                } catch (IllegalArgumentException e) {
                    System.out.println(e.getMessage());
                }
                System.out.println(label.getAlignment());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length == 0) {
            write("/data/guest.bin");
            read("/data/jdk.bin");
        } else if ("write".equals(args[0])) write(args[1]);
        else if ("read".equals(args[0])) read(args[1]);
        else {
            for (int i = 0; i < 4; i++) {
                try (ObjectInputStream in = new ObjectInputStream(new FileInputStream(args[1] + i))) {
                    in.readObject();
                    throw new AssertionError("display required");
                } catch (HeadlessException expected) {
                    System.out.println("headless " + i);
                }
            }
        }
    }
}
