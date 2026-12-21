package demo;

import java.awt.*;
import java.awt.event.*;

public class BrowserFrames {
    private final Frame editor = new Frame("Editor");
    private final Frame tools = new Frame("Tools");
    private final Label state = new Label("Waiting");

    public static void main(String[] args) {
        new BrowserFrames().open();
    }

    void install(Frame frame) {
        frame.setLayout(new FlowLayout());
        frame.setSize(300, 160);
        frame.addWindowListener(new WindowAdapter() {
            public void windowClosing(WindowEvent e) { e.getWindow().dispose(); }
            public void windowClosed(WindowEvent e) {
                if (e.getWindow() == tools) state.setText("Tools closed");
            }
        });
        WindowFocusListener tracker = new WindowAdapter() {
            public void windowGainedFocus(WindowEvent e) {
                if (e.getWindow() != frame || !frame.isFocused()) throw new AssertionError();
                if (e.getOppositeWindow() == tools && frame == editor) state.setText("Tools to Editor");
            }
            public void windowLostFocus(WindowEvent e) {
                if (e.getWindow() != frame || frame.isFocused()) throw new AssertionError();
            }
        };
        frame.addWindowFocusListener(tracker);
        if (frame.getWindowFocusListeners()[0] != tracker) throw new AssertionError();
        frame.removeWindowFocusListener(tracker);
        if (frame.getWindowFocusListeners().length != 0) throw new AssertionError();
        frame.addWindowFocusListener(tracker);
        MenuBar bar = new MenuBar();
        Menu actions = bar.add(new Menu("Actions"));
        MenuItem select = actions.add(new MenuItem("Select", new MenuShortcut(KeyEvent.VK_K)));
        select.addActionListener(e -> state.setText("Selected " + frame.getTitle()));
        frame.setMenuBar(bar);
    }

    void open() {
        install(editor);
        install(tools);
        editor.setLocation(40, 35);
        tools.setLocation(280, 75);
        Button reopen = new Button("Show tools");
        reopen.addActionListener(e -> tools.setVisible(true));
        editor.add(reopen);
        editor.add(state);
        Button target = new Button("Options");
        tools.add(target);
        PopupMenu popup = new PopupMenu("Tool options");
        target.add(popup);
        MenuItem choose = popup.add(new MenuItem("Choose"));
        choose.addActionListener(e -> state.setText("Chosen"));
        target.addMouseListener(new MouseAdapter() {
            public void mouseReleased(MouseEvent e) {
                if (e.isPopupTrigger()) popup.show(e.getComponent(), e.getX(), e.getY());
            }
        });
        editor.setVisible(true);
        tools.setVisible(true);
        if (Frame.getFrames().length != 2 || Window.getWindows().length != 2) throw new AssertionError();
        tools.toBack();
        if (!editor.isActive()) throw new AssertionError();
        tools.toFront();
        if (!target.requestFocusInWindow()) throw new AssertionError();
    }
}
