package demo;

import java.awt.*;
import java.awt.event.*;
import javax.accessibility.AccessibleState;

public class BrowserMenuBar {
    static class TestBar extends MenuBar {
        Object lock() { return getTreeLock(); }
    }

    public static void main(String[] args) {
        Frame frame = new Frame("Menus");
        if (frame.getToolkit().getMenuShortcutKeyMask() != InputEvent.CTRL_MASK)
            throw new AssertionError("menu shortcut mask");
        if (frame.getToolkit().areExtraMouseButtonsEnabled()
                || !"Ctrl+Shift".equals(KeyEvent.getKeyModifiersText(InputEvent.CTRL_MASK | InputEvent.SHIFT_MASK))
                || !"Alt+Button2".equals(MouseEvent.getMouseModifiersText(InputEvent.BUTTON2_MASK | InputEvent.BUTTON2_DOWN_MASK))
                || !"Ctrl+Button3".equals(InputEvent.getModifiersExText(InputEvent.CTRL_DOWN_MASK | InputEvent.BUTTON3_DOWN_MASK)))
            throw new AssertionError("modifier text");
        frame.setLayout(new FlowLayout());
        TestBar bar = new TestBar();
        if (bar.lock() != frame.getTreeLock()) throw new AssertionError();
        bar.getAccessibleContext().setAccessibleName("Main menu");
        frame.setMenuBar(bar);
        Menu file = bar.add(new Menu("File", true));
        frame.setLocale(java.util.Locale.JAPAN);
        if (bar.getAccessibleContext().getLocale() != java.util.Locale.JAPAN ||
                file.getAccessibleContext().getLocale() != java.util.Locale.getDefault())
            throw new AssertionError("menu locale");
        file.disable();
        if (file.isEnabled()) throw new AssertionError();
        file.enable(true);
        if (!file.isEnabled()) throw new AssertionError();
        Menu options = new Menu("Options");
        if (bar.getAccessibleContext().getAccessibleParent() != frame ||
                bar.getAccessibleContext().getAccessibleChild(0) != file ||
                file.getAccessibleContext().getAccessibleParent() != bar ||
                file.getAccessibleContext().getAccessibleIndexInParent() != 0 ||
                !"File".equals(file.getAccessibleContext().getAccessibleName()))
            throw new AssertionError();
        if (!file.isTearOff() || options.isTearOff()) throw new AssertionError();
        Label state = new Label("Waiting");
        CheckboxMenuItem preview = new CheckboxMenuItem("Preview", false);
        AWTEvent[] observed = new AWTEvent[1];
        AWTEventListener observer = event -> {
            if (event.getSource() instanceof MenuItem) observed[0] = event;
        };
        frame.getToolkit().addAWTEventListener(observer, AWTEvent.ACTION_EVENT_MASK | AWTEvent.ITEM_EVENT_MASK);
        preview.addItemListener(e -> {
            if (observed[0] != e) throw new AssertionError("menu item observer");
            if (e.getItemSelectable() != preview || !e.getItem().equals("Preview") ||
                    e.getStateChange() != (preview.getState() ? ItemEvent.SELECTED : ItemEvent.DESELECTED))
                throw new AssertionError();
            if (preview.getAccessibleContext().getAccessibleStateSet().contains(AccessibleState.CHECKED)
                    != preview.getState()) throw new AssertionError();
            state.setText("Preview " + preview.getState());
        });
        options.add(preview);
        file.add(options);
        file.addSeparator();
        MenuItem save = file.add(new MenuItem("Save", new MenuShortcut(KeyEvent.VK_S)));
        save.setActionCommand("save");
        save.addActionListener(e -> {
            if ("Save".equals(save.getLabel()) ? observed[0] != e : observed[0] != null)
                throw new AssertionError("menu action observer");
            state.setText(e.getActionCommand() + " " + preview.getState());
        });
        MenuItem disabled = file.add(new MenuItem("Unavailable"));
        disabled.setEnabled(false);
        disabled.addActionListener(e -> state.setText("Unexpected"));
        Menu extra = bar.add(new Menu("Extra"));
        MenuShortcut shifted = new MenuShortcut(KeyEvent.VK_F2, true);
        MenuShortcut duplicate = new MenuShortcut(KeyEvent.VK_S);
        options.setShortcut(new MenuShortcut(KeyEvent.VK_Z));
        preview.setShortcut(shifted);
        disabled.setShortcut(duplicate);
        java.util.Enumeration<MenuShortcut> snapshot = bar.shortcuts();
        if (bar.getShortcutMenuItem(new MenuShortcut(KeyEvent.VK_F2, true)) != preview
                || bar.getShortcutMenuItem(new MenuShortcut(KeyEvent.VK_F2)) != null
                || bar.getShortcutMenuItem(duplicate) != save
                || bar.getShortcutMenuItem(options.getShortcut()) != null
                || !"Ctrl+Shift+F2".equals(shifted.toString())) throw new AssertionError("lookup");
        MenuShortcut original = save.getShortcut();
        bar.deleteShortcut(duplicate);
        if (save.getShortcut() != null || disabled.getShortcut() != null
                || bar.getShortcutMenuItem(duplicate) != null || preview.getShortcut() != shifted
                || snapshot.nextElement() != shifted || snapshot.nextElement() != original
                || snapshot.nextElement() != duplicate || snapshot.hasMoreElements())
            throw new AssertionError("shortcut snapshot");
        save.setShortcut(original);
        options.deleteShortcut();
        extra.add("temporary");
        extra.remove(0);
        extra.add("again");
        extra.removeAll();
        bar.remove(extra);
        if (extra.getParent() != null || extra.getItemCount() != 0 ||
                frame.getMenuBar() != bar || bar.getMenuCount() != 1 || bar.getMenu(0) != file ||
                file.getParent() != bar || file.getItemCount() != 4 || file.getItem(2) != save ||
                save.getShortcut().getKey() != KeyEvent.VK_S) throw new AssertionError();

        Button more = new Button("More");
        more.addMouseListener(new MouseAdapter() {
            public void mouseReleased(MouseEvent event) {
                if (event.getButton() == MouseEvent.BUTTON2) {
                    state.setText(MouseEvent.getMouseModifiersText(event.getModifiers())
                            + " released " + event.getModifiersEx());
                }
            }
        });
        PopupMenu popup = new PopupMenu("Other actions");
        more.add(popup);
        MenuItem choose = popup.add(new MenuItem("Choose"));
        choose.addActionListener(e -> {
            if (observed[0] != e) throw new AssertionError("popup observer");
            frame.getToolkit().removeAWTEventListener(observer);
            observed[0] = null;
            state.setText(e.getActionCommand());
            file.remove(disabled);
            save.setLabel("Save again");
            bar.deleteShortcut(shifted);
            save.setShortcut(new MenuShortcut(KeyEvent.VK_ENTER));
        });
        more.addActionListener(e -> popup.show(more, 8, 9));
        frame.add(more);
        frame.add(state);
        if (frame.getComponentCount() != 2) throw new AssertionError();
        frame.setSize(480, 320);
        frame.setVisible(true);
    }
}
