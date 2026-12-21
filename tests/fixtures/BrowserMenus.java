package demo;

import java.awt.*;
import java.awt.event.*;

public class BrowserMenus {
    private final Frame frame = new Frame("Menu test");
    private final Label state = new Label("Waiting");
    private final Button reset = new Button("Reset");
    private boolean approved;

    public static void main(String[] args) {
        new BrowserMenus().open();
    }

    void open() {
        MenuBar bar = new MenuBar();
        Menu file = bar.add(new Menu("File"));
        Menu options = new Menu("Options");
        CheckboxMenuItem preview = new CheckboxMenuItem("Preview");
        preview.addItemListener(e -> state.setText("Preview " + preview.getState()));
        options.add(preview);
        file.add(options);
        file.addSeparator();
        MenuItem apply = file.add(new MenuItem("Apply", new MenuShortcut(KeyEvent.VK_S)));
        apply.setActionCommand("save");
        apply.addActionListener(e -> confirm(e.getActionCommand()));
        frame.setMenuBar(bar);
        frame.setLayout(new FlowLayout());
        reset.addActionListener(e -> state.setText("Reset clicked"));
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
        Dialog dialog = new Dialog(frame, "Confirm " + command, true);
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
