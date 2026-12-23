package demo;

import java.awt.*;
import java.awt.event.*;

public class BrowserMenus {
    static class OldFrame extends Frame {
        Object last;
        Object origin;
        OldFrame() { super("Menu test"); }
        public boolean action(Event event, Object arg) {
            last = arg;
            origin = event.target;
            return true;
        }
    }
    private final Frame frame = new Frame("Menu test") {
        public boolean action(Event e, Object argument) {
            if (e.target != reset || !"Reset".equals(argument)) return false;
            state.setText("Reset clicked");
            return true;
        }
    };
    private final Label state = new Label("Waiting");
    private final Button reset = new Button("Reset");
    private boolean approved;

    public static void main(String[] args) {
        new BrowserMenus().open();
    }

    static class Preview extends CheckboxMenuItem {
        int items, actions, processed;
        Preview() {
            super("Preview");
            enableEvents(AWTEvent.ITEM_EVENT_MASK | AWTEvent.ACTION_EVENT_MASK);
        }
        void disableActions() { disableEvents(AWTEvent.ACTION_EVENT_MASK); }
        protected void processEvent(AWTEvent e) {
            processed++;
            super.processEvent(e);
        }
        protected void processItemEvent(ItemEvent e) {
            items++;
            super.processItemEvent(e);
        }
        protected void processActionEvent(ActionEvent e) {
            actions++;
            super.processActionEvent(e);
        }
    }

    // Also run directly against a graphical OpenJDK without opening a frame.
    public static class DispatchProbe {
        static void selection(ItemSelectable control, String expected) {
            Object[] selected = control.getSelectedObjects();
            if (expected == null) {
                if (selected != null) throw new AssertionError();
                return;
            }
            if (selected.length != 1 || !expected.equals(selected[0])) throw new AssertionError();
            selected[0] = "edited";
            if (!expected.equals(control.getSelectedObjects()[0])) throw new AssertionError();
        }
        public static void main(String[] args) {
            OldFrame old = new OldFrame();
            MenuBar oldBar = new MenuBar();
            old.setMenuBar(oldBar);
            Menu oldMenu = oldBar.add(new Menu("Legacy"));
            MenuItem command = oldMenu.add(new MenuItem("Save"));
            command.dispatchEvent(new ActionEvent(command, ActionEvent.ACTION_PERFORMED, "custom"));
            if (!"Save".equals(old.last) || old.origin != command) throw new AssertionError();
            CheckboxMenuItem toggle = new CheckboxMenuItem("Check");
            oldMenu.add(toggle);
            toggle.dispatchEvent(new ItemEvent(toggle, ItemEvent.ITEM_STATE_CHANGED, "Check", ItemEvent.SELECTED));
            if (!Boolean.TRUE.equals(old.last) || old.origin != toggle) throw new AssertionError();
            if (command.postEvent(new Event(command, Event.ACTION_EVENT, "legacy")) ||
                    !"legacy".equals(old.last)) throw new AssertionError();
            old.dispose();
            Menu root = new Menu("Root");
            Menu sub = new Menu("Sub");
            root.add(sub);
            Preview child = new Preview();
            sub.add(child);
            int[] delivered = {0};
            root.addActionListener(e -> {
                if (e.getSource() != root || !"run".equals(e.getActionCommand())) throw new AssertionError();
                delivered[0]++;
            });
            child.dispatchEvent(new ActionEvent(child, ActionEvent.ACTION_PERFORMED, "run"));
            child.disableActions();
            ActionEvent forwarded = new ActionEvent(child, ActionEvent.ACTION_PERFORMED, "run");
            child.dispatchEvent(forwarded);
            if (forwarded.getSource() != root || delivered[0] != 1) throw new AssertionError();
            ActionListener local = e -> delivered[0] += 10;
            child.addActionListener(local);
            child.dispatchEvent(new ActionEvent(child, ActionEvent.ACTION_PERFORMED, "run"));
            child.removeActionListener(local);
            child.dispatchEvent(new ItemEvent(child, ItemEvent.ITEM_STATE_CHANGED, "Preview", ItemEvent.SELECTED));
            if (child.items != 1 || child.actions != 2 || child.processed != 3 || delivered[0] != 11)
                throw new AssertionError();
            selection(child, null);
            child.setState(true);
            selection(child, "Preview");

            MenuItem untouched = sub.add(new MenuItem("Untouched"));
            ActionEvent ignored = new ActionEvent(untouched, ActionEvent.ACTION_PERFORMED, "run");
            untouched.dispatchEvent(ignored);
            if (ignored.getSource() != untouched) throw new AssertionError();
            sub.addActionListener(local);
            sub.removeActionListener(local);
            untouched.dispatchEvent(ignored);
            if (ignored.getSource() != root || delivered[0] != 12) throw new AssertionError();

            Checkbox box = new Checkbox("Box");
            selection(box, null);
            box.setState(true);
            selection(box, "Box");
            Choice choice = new Choice();
            selection(choice, null);
            choice.add("First");
            selection(choice, "First");
            List list = new List();
            if (list.getSelectedObjects().length != 0) throw new AssertionError();
            list.add("One");
            list.select(0);
            selection(list, "One");
        }
    }

    void open() {
        DispatchProbe.main(new String[0]);
        MenuBar bar = new MenuBar();
        Menu file = bar.add(new Menu("File"));
        Menu options = new Menu("Options");
        Preview preview = new Preview();
        preview.addItemListener(e -> {
            if (preview.items != preview.processed || preview.items == 0 || e.getSource() != preview)
                throw new AssertionError();
            state.setText("Preview " + preview.getState());
        });
        options.add(preview);
        file.add(options);
        file.addSeparator();
        MenuItem apply = file.add(new MenuItem("Apply", new MenuShortcut(KeyEvent.VK_S)));
        apply.setActionCommand("save");
        file.addActionListener(e -> {
            if (e.getSource() != file) throw new AssertionError();
            confirm(e.getActionCommand());
        });
        frame.setMenuBar(bar);
        frame.setLayout(new FlowLayout());
        reset.setActionCommand("different from label");
        Button inspect = new Button("Inspect");
        inspect.addActionListener(e -> {
            Dialog info = new Dialog(frame, "Details");
            Button done = new Button("Done");
            done.addActionListener(event -> info.dispose());
            info.add(done);
            info.setVisible(true);
            state.setText("Inspecting");
        });
        frame.add(reset);
        frame.add(inspect);
        frame.add(state);
        frame.setSize(440, 240);
        frame.setVisible(true);
    }

    void confirm(String command) {
        approved = false;
        Dialog dialog = new Dialog(frame, Dialog.ModalityType.APPLICATION_MODAL);
        dialog.setTitle("Confirm " + command);
        if (!dialog.isModal() || dialog.getOwner() != frame || dialog.isVisible())
            throw new AssertionError();
        dialog.setLayout(new FlowLayout());
        Button ok = new Button("OK");
        ok.addActionListener(e -> {
            approved = true;
            dialog.dispose();
        });
        dialog.add(ok);
        dialog.addWindowListener(new WindowAdapter() {
            public void windowOpened(WindowEvent e) {
                if (e.getID() != WindowEvent.WINDOW_OPENED || e.getWindow() != dialog)
                    throw new AssertionError();
                System.out.println("opened");
            }
            public void windowClosing(WindowEvent e) {
                if (e.getID() != WindowEvent.WINDOW_CLOSING) throw new AssertionError();
                System.out.println("closing");
                e.getWindow().dispose();
            }
            public void windowClosed(WindowEvent e) {
                if (e.getID() != WindowEvent.WINDOW_CLOSED || e.getWindow().isVisible())
                    throw new AssertionError();
                System.out.println("closed");
            }
        });
        dialog.pack();
        dialog.setVisible(true);
        if (dialog.isVisible()) throw new AssertionError();
        state.setText(approved ? "Approved" : "Cancelled");
    }
}
