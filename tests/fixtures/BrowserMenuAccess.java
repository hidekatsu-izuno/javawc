package demo;

import java.awt.*;
import javax.accessibility.*;

public class BrowserMenuAccess {
    private final Label status = new Label("Waiting");
    private int saved;

    public static void main(String[] args) { new BrowserMenuAccess().open(); }

    private void open() {
        Frame frame = new Frame("Menu access");
        frame.setLayout(new GridLayout(4, 1, 2, 4));
        AccessibleContext frameCtx = frame.getAccessibleContext();
        if (frameCtx.getAccessibleRole() != AccessibleRole.FRAME ||
                !frameCtx.getAccessibleStateSet().contains(AccessibleState.RESIZABLE))
            throw new AssertionError();
        frame.setResizable(false);
        if (frameCtx.getAccessibleStateSet().contains(AccessibleState.RESIZABLE))
            throw new AssertionError();
        frame.setResizable(true);

        Dialog dialog = new Dialog(frame, "Confirm", true);
        AccessibleContext dialogCtx = dialog.getAccessibleContext();
        if (dialogCtx.getAccessibleRole() != AccessibleRole.DIALOG ||
                !dialogCtx.getAccessibleStateSet().contains(AccessibleState.MODAL) ||
                !dialogCtx.getAccessibleStateSet().contains(AccessibleState.RESIZABLE))
            throw new AssertionError();
        dialog.setResizable(false);
        if (dialogCtx.getAccessibleStateSet().contains(AccessibleState.RESIZABLE))
            throw new AssertionError();

        Canvas canvas = new Canvas();
        canvas.setSize(120, 40);
        AccessibleContext canvasCtx = canvas.getAccessibleContext();
        if (canvasCtx.getAccessibleRole() != AccessibleRole.CANVAS)
            throw new AssertionError();

        ScrollPane pane = new ScrollPane();
        pane.add(canvas);
        AccessibleContext paneCtx = pane.getAccessibleContext();
        if (paneCtx.getAccessibleRole() != AccessibleRole.SCROLL_PANE ||
                paneCtx.getAccessibleChildrenCount() != 1)
            throw new AssertionError();

        AccessibleContext labelCtx = status.getAccessibleContext();
        if (labelCtx.getAccessibleRole() != AccessibleRole.LABEL ||
                !"Waiting".equals(labelCtx.getAccessibleName()))
            throw new AssertionError();

        Choice theme = new Choice();
        theme.add("Light");
        theme.add("Dark");
        AccessibleContext choiceCtx = theme.getAccessibleContext();
        choiceCtx.setAccessibleName("Theme");
        AccessibleAction choiceAction = choiceCtx.getAccessibleAction();
        if (choiceCtx.getAccessibleRole() != AccessibleRole.COMBO_BOX ||
                choiceAction == null ||
                choiceAction.getAccessibleActionCount() != 0 ||
                choiceAction.getAccessibleActionDescription(0) != null ||
                choiceAction.doAccessibleAction(0))
            throw new AssertionError();

        MenuBar bar = new MenuBar();
        frame.setMenuBar(bar);
        AccessibleContext barCtx = bar.getAccessibleContext();
        barCtx.setAccessibleName("Main menu");
        if (barCtx.getAccessibleRole() != AccessibleRole.MENU_BAR ||
                barCtx.getAccessibleParent() != frame ||
                barCtx.getAccessibleComponent() == null ||
                barCtx.getAccessibleSelection() == null ||
                barCtx.getAccessibleSelection().getAccessibleSelectionCount() != 0)
            throw new AssertionError();

        Menu file = new Menu("File");
        bar.add(file);
        AccessibleContext fileCtx = file.getAccessibleContext();
        if (fileCtx.getAccessibleRole() != AccessibleRole.MENU ||
                fileCtx.getAccessibleParent() != bar ||
                fileCtx.getAccessibleIndexInParent() != 0 ||
                !"File".equals(fileCtx.getAccessibleName()))
            throw new AssertionError();

        fileCtx.setAccessibleName("File operations");
        fileCtx.setAccessibleDescription("Commands for files");
        MenuItem save = new MenuItem("Save");
        file.add(save);
        AccessibleContext saveCtx = save.getAccessibleContext();
        AccessibleAction saveAction = saveCtx.getAccessibleAction();
        AccessibleValue saveValue = saveCtx.getAccessibleValue();
        if (saveCtx.getAccessibleRole() != AccessibleRole.MENU_ITEM ||
                saveCtx.getAccessibleParent() != file ||
                saveCtx.getAccessibleIndexInParent() != 0 ||
                !"Save".equals(saveCtx.getAccessibleName()) ||
                saveAction == null ||
                saveAction.getAccessibleActionCount() != 1 ||
                !"click".equals(saveAction.getAccessibleActionDescription(0)) ||
                saveAction.getAccessibleActionDescription(1) != null ||
                saveAction.doAccessibleAction(1) ||
                saveValue == null ||
                saveValue.getCurrentAccessibleValue().intValue() != 0 ||
                saveValue.setCurrentAccessibleValue(Integer.valueOf(1)))
            throw new AssertionError();

        CheckboxMenuItem autosave = new CheckboxMenuItem("Auto save", true);
        file.add(autosave);
        AccessibleContext checkCtx = autosave.getAccessibleContext();
        if (checkCtx.getAccessibleRole() != AccessibleRole.CHECK_BOX ||
                checkCtx.getAccessibleParent() != file ||
                checkCtx.getAccessibleIndexInParent() != 1 ||
                checkCtx.getAccessibleAction().getAccessibleActionCount() != 0 ||
                checkCtx.getAccessibleAction().doAccessibleAction(0) ||
                checkCtx.getAccessibleValue().getCurrentAccessibleValue() != null)
            throw new AssertionError();

        PopupMenu popup = new PopupMenu("Tools");
        canvas.add(popup);
        AccessibleContext popupCtx = popup.getAccessibleContext();
        if (popupCtx.getAccessibleRole() != AccessibleRole.POPUP_MENU ||
                popupCtx.getAccessibleParent() != canvas)
            throw new AssertionError();

        save.addActionListener(e -> {
            saved++;
            status.setText("Saved " + saved + " " + e.getActionCommand());
        });
        Button trigger = new Button("Trigger");
        trigger.addActionListener(e -> {
            int before = saved;
            if (!saveAction.doAccessibleAction(0) || saved != before)
                throw new AssertionError();
        });

        frame.add(theme);
        frame.add(pane);
        frame.add(trigger);
        frame.add(status);
        frame.setSize(420, 320);
        frame.setVisible(true);
    }
}
