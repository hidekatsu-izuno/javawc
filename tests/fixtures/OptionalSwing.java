import javax.swing.*;
import javax.swing.table.DefaultTableModel;
import javax.swing.tree.*;
public class OptionalSwing {
    public static void main(String[] args) {
        DefaultListModel<String> items = new DefaultListModel<>();
        items.addElement("one");
        items.addElement("two");
        System.out.println(items.remove(0) + "/" + items.get(0));
        DefaultComboBoxModel<String> combo = new DefaultComboBoxModel<>();
        combo.addElement("first");
        System.out.println(combo.getSelectedItem());
        DefaultBoundedRangeModel range = new DefaultBoundedRangeModel(0, 2, 0, 10);
        range.addChangeListener(e -> System.out.println("change " + range.getValue()));
        range.setValue(12);
        DefaultTableModel table = new DefaultTableModel(1, 2);
        table.addTableModelListener(e -> System.out.println("column " + e.getColumn()));
        table.setValueAt("hello", 0, 1);
        System.out.println(table.getValueAt(0, 1));
        DefaultMutableTreeNode root = new DefaultMutableTreeNode("root");
        DefaultTreeModel tree = new DefaultTreeModel(root);
        tree.insertNodeInto(new DefaultMutableTreeNode("child"), root, 0);
        System.out.println(tree.getChild(root, 0));
    }
}
