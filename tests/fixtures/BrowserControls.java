package demo;

import java.awt.*;

public class BrowserControls {
    public static void main(String[] args) {
        EventQueue.invokeLater(BrowserControls::open);
    }
    private static void open() {
        if (!EventQueue.isDispatchThread()) throw new AssertionError();
        Frame frame = new Frame("Controls");
        frame.setLayout(new GridLayout(0, 2, 6, 4));
        Label result = new Label("Waiting");
        Choice color = new Choice();
        color.getAccessibleContext().setAccessibleName("Color");
        color.add("Red");
        color.add("Blue");
        color.add("Green");
        color.add("Yellow");
        color.add("Orange");
        if (!color.getItem(4).equals("Orange") || color.getSelectedIndex() != 0)
            throw new AssertionError();
        color.addItemListener(e -> result.setText(e.getItem() + " " + color.getSelectedIndex()));
        frame.add(color);
        List list = new List(3, true);
        list.getAccessibleContext().setAccessibleName("Items");
        list.add("First");
        list.add("Second");
        list.select(0);
        list.addItemListener(e -> result.setText("Selected " + list.getSelectedItems().length + " " + e.getStateChange()));
        int[] activations = {0};
        list.addKeyListener(new java.awt.event.KeyAdapter() {
            public void keyPressed(java.awt.event.KeyEvent event) {
                if (event.getKeyCode() == java.awt.event.KeyEvent.VK_ENTER && event.isControlDown()) {
                    event.consume();
                    result.setText("List blocked");
                }
            }
        });
        list.addActionListener(event -> result.setText("Activate " + event.getActionCommand()
                + " " + event.getModifiers() + " " + ++activations[0]));
        frame.add(list);

        CheckboxGroup group = new CheckboxGroup();
        Checkbox a = new Checkbox("A", group, true);
        Checkbox b = new Checkbox("B", group, false);
        b.addItemListener(e -> result.setText(group.getSelectedCheckbox().getLabel() + " " + a.getState()));
        frame.add(a);
        frame.add(b);
        TextArea notes = new TextArea("memo", 3, 18);
        notes.getAccessibleContext().setAccessibleName("Notes");
        notes.append("!");
        notes.insert("😀", 1);
        notes.select(1, 3);
        if (!"😀".equals(notes.getSelectedText())) throw new AssertionError();
        notes.replaceRange("", 1, 3);
        notes.selectAll();
        if (!"memo!".equals(notes.getSelectedText())) throw new AssertionError();
        notes.setCaretPosition(100);
        if (notes.getCaretPosition() != 5) throw new AssertionError();
        try {
            notes.setCaretPosition(-1);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        notes.setSelectionStart(1);
        notes.setSelectionEnd(4);
        notes.setEditable(false);
        if (notes.isEditable() || !"emo".equals(notes.getSelectedText())) throw new AssertionError();
        notes.setEditable(true);
        notes.addTextListener(e -> result.setText("Edit " + notes.getText().length()));
        frame.add(notes);

        Scrollbar bar = new Scrollbar(Scrollbar.HORIZONTAL, 30, 10, 0, 100);
        Adjustable range = bar;
        range.setMaximum(Integer.MIN_VALUE);
        if (range.getMinimum() != Integer.MIN_VALUE || range.getMaximum() != Integer.MIN_VALUE + 1 ||
                range.getVisibleAmount() != 1) throw new AssertionError("range minimum");
        range.setMinimum(10);
        range.setMaximum(37);
        range.setVisibleAmount(50);
        if (range.getVisibleAmount() != 27 || range.getValue() != 10) throw new AssertionError("range");
        bar.setValues(30, 10, 0, 100);
        bar.setUnitIncrement(3);
        bar.setBlockIncrement(17);
        if (bar.getUnitIncrement() != 3 || bar.getBlockIncrement() != 17 ||
                color.getItemCount() != 5 || !color.getSelectedItem().equals("Red") ||
                list.getSelectedIndex() != 0 || !list.isMultipleMode()) throw new AssertionError();
        bar.getAccessibleContext().setAccessibleName("Volume");
        bar.addAdjustmentListener(e -> result.setText("Level " + e.getValue()));
        frame.add(bar);
        Button remove = new Button("Remove");
        remove.addActionListener(e -> {
            frame.remove(notes);
            result.setText("Remaining " + frame.getComponentCount());
        });
        frame.add(remove);
        frame.add(result);
        frame.addWindowListener(new java.awt.event.WindowAdapter() {
            public void windowOpened(java.awt.event.WindowEvent e) { System.out.println("opened"); }
            public void windowClosing(java.awt.event.WindowEvent e) { System.out.println("closing"); e.getWindow().dispose(); }
            public void windowClosed(java.awt.event.WindowEvent e) { System.out.println("closed"); }
        });
        frame.setSize(new Dimension(480, 320));
        if (frame.getBounds().width != 480 || frame.getSize().height != 320) throw new AssertionError();
        frame.setVisible(true);
    }
}
