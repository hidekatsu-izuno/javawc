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
        frame.setLayout(new FlowLayout());
        TestBar bar = new TestBar();
        if (bar.lock() != frame.getTreeLock()) throw new AssertionError();
        bar.getAccessibleContext().setAccessibleName("Main menu");
        frame.setMenuBar(bar);
        Menu file = bar.add(new Menu("File", true));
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
        preview.addItemListener(e -> {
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
        save.addActionListener(e -> state.setText(e.getActionCommand() + " " + preview.getState()));
        MenuItem disabled = file.add(new MenuItem("Unavailable"));
        disabled.setEnabled(false);
        disabled.addActionListener(e -> state.setText("Unexpected"));
        Menu extra = bar.add(new Menu("Extra"));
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
        PopupMenu popup = new PopupMenu("Other actions");
        more.add(popup);
        MenuItem choose = popup.add(new MenuItem("Choose"));
        choose.addActionListener(e -> {
            state.setText(e.getActionCommand());
            file.remove(disabled);
            save.setLabel("Save again");
        });
        more.addActionListener(e -> popup.show(more, 8, 9));
        frame.add(more);
        frame.add(state);
        if (frame.getComponentCount() != 2) throw new AssertionError();
        frame.setSize(480, 320);
        frame.setVisible(true);
    }
}
