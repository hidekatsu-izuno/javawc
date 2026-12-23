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
            public void windowActivated(WindowEvent e) {
                if (e.getWindow() != frame || !frame.isActive() ||
                        KeyboardFocusManager.getCurrentKeyboardFocusManager().getActiveWindow() != frame)
                    throw new AssertionError();
            }
            public void windowDeactivated(WindowEvent e) {
                if (frame.isActive() || e.getOppositeWindow() == frame) throw new AssertionError();
            }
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
        if (!bar.getName().startsWith("menubar") || !actions.getName().startsWith("menu")
                || !select.getName().startsWith("menuitem")) throw new AssertionError();
        select.setName("selectCommand");
        if (!"selectCommand".equals(select.getName())) throw new AssertionError();
        frame.setMenuBar(bar);
    }

    void open() {
        if (!"frame0".equals(tools.getName()) || !"frame1".equals(editor.getName()))
            throw new AssertionError();
        int[] titles = {0};
        editor.addPropertyChangeListener("title", event -> titles[0]++);
        editor.setTitle(null);
        if (!"".equals(editor.getTitle())) throw new AssertionError();
        editor.setTitle("Editor");
        if (titles[0] != 2) throw new AssertionError();
        editor.setName("editorWindow");
        if (!"editorWindow".equals(editor.getName())) throw new AssertionError();
        install(editor);
        install(tools);
        editor.setLocation(40, 35);
        tools.setLocation(280, 75);
        Button reopen = new Button("Show tools");
        reopen.addActionListener(e -> tools.setVisible(true));
        if (!reopen.getName().startsWith("button") || reopen.isMaximumSizeSet()) throw new AssertionError();
        reopen.setMaximumSize(new Dimension(200, 60));
        if (!reopen.isMaximumSizeSet() || reopen.getMaximumSize().width != 200) throw new AssertionError();
        editor.add(reopen);
        Button pin = new Button("Pin tools");
        pin.addActionListener(e -> {
            if (tools.isAlwaysOnTop()) {
                tools.toBack();
                if (tools.isAlwaysOnTop()) throw new AssertionError();
                state.setText("Unpinned");
            } else {
                tools.setAlwaysOnTop(true);
                editor.toFront();
                if (!tools.isAlwaysOnTop() || !editor.isActive()) throw new AssertionError();
                state.setText("Pinned");
            }
        });
        editor.add(pin);
        editor.add(state);
        Button target = new Button("Options");
        tools.add(target);
        target.addActionListener(e -> {
            editor.setAutoRequestFocus(!editor.isAutoRequestFocus());
            editor.toFront();
            state.setText(editor.isAutoRequestFocus() ? "Raised with focus" : "Raised without focus");
        });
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
        if (!editor.isActive() || tools.isActive()) throw new AssertionError();
        Frame[] snapshot = Frame.getFrames();
        if (snapshot[0] != editor || snapshot[1] != tools) throw new AssertionError();
        snapshot[0] = null;
        if (Frame.getFrames()[0] != editor) throw new AssertionError();
        if (!editor.isAlwaysOnTopSupported() || editor.isAlwaysOnTop()) throw new AssertionError();
        int[] changes = {0};
        editor.addPropertyChangeListener("alwaysOnTop", e -> {
            if (e.getSource() != editor || !e.getPropertyName().equals("alwaysOnTop") ||
                    e.getOldValue().equals(e.getNewValue()) ||
                    ((Boolean)e.getNewValue()).booleanValue() != editor.isAlwaysOnTop())
                throw new AssertionError();
            changes[0]++;
        });
        editor.setAlwaysOnTop(true);
        Dialog owned = new Dialog(editor);
        if (!owned.isAlwaysOnTop()) throw new AssertionError();
        owned.toBack();
        if (owned.isAlwaysOnTop() || !editor.isAlwaysOnTop()) throw new AssertionError();
        editor.setAlwaysOnTop(true);
        if (!owned.isAlwaysOnTop()) throw new AssertionError();
        editor.setAlwaysOnTop(false);
        if (owned.isAlwaysOnTop() || changes[0] != 2) throw new AssertionError();
        if (Window.getWindows().length != 3 || Window.getOwnerlessWindows().length != 2 ||
                editor.getOwnedWindows().length != 1 || editor.getOwnedWindows()[0] != owned ||
                tools.getOwnedWindows().length != 0 || Frame.getFrames().length != 2)
            throw new AssertionError();
        tools.toFront();
    }
}
