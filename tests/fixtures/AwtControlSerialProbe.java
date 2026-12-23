import java.awt.*;
import java.awt.event.*;
import java.io.*;

public class AwtControlSerialProbe {
    static final class Listener implements ActionListener, ItemListener, Serializable {
        private static final long serialVersionUID = 1L;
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
        move(a, b);
        try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(path))) {
            out.writeObject(label);
            out.writeObject(button);
            out.writeObject(group);
            out.writeObject(a);
            out.writeObject(b);
            out.writeObject(listener);
        }
        Object[] controls = {label, button, a};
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
            Listener listener = (Listener) in.readObject();
            if (!"status".equals(label.getText()) || label.getAlignment() != Label.RIGHT
                    || !"confirm".equals(button.getLabel()) || !"accept".equals(button.getActionCommand())
                    || button.getActionListeners().length != 1 || button.getActionListeners()[0] != listener
                    || b.getItemListeners()[0] != listener || b.getCheckboxGroup() != group
                    || a.getCheckboxGroup() != group || group.getSelectedCheckbox() != a)
                throw new AssertionError("restored controls");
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
            for (int i = 0; i < 3; i++) {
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
