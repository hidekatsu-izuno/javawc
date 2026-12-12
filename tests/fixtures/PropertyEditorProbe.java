import java.beans.PropertyChangeListener;
import java.beans.PropertyEditor;
import java.beans.PropertyEditorSupport;

public class PropertyEditorProbe {
    static class NumberEditor extends PropertyEditorSupport {
        @Override public void setAsText(String text) {
            setValue(Integer.valueOf(text));
        }
    }

    public static void main(String[] args) {
        PropertyEditorSupport support = new PropertyEditorSupport();
        PropertyEditor editor = support;
        System.out.println(support.getSource() == editor);
        System.out.println(editor.getAsText() == null);
        System.out.println(editor.getJavaInitializationString());
        System.out.println(editor.isPaintable() || editor.supportsCustomEditor()
                || editor.getTags() != null || editor.getCustomEditor() != null);
        editor.paintValue(null, null);
        try {
            editor.setAsText("first");
            throw new AssertionError();
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
        PropertyChangeListener listener = event -> System.out.println(event.getSource()
                + "/" + event.getPropertyName() + "/" + event.getOldValue()
                + "/" + event.getNewValue() + "/" + editor.getAsText());
        support.setSource("source");
        editor.addPropertyChangeListener(event -> editor.removePropertyChangeListener(listener));
        editor.addPropertyChangeListener(listener);
        editor.addPropertyChangeListener(listener);
        editor.setValue("hello");
        editor.setAsText("world");
        support.firePropertyChange();
        System.out.println(editor.getValue());
        PropertyEditor number = new NumberEditor();
        number.setAsText("042");
        System.out.println(number.getAsText());
        System.out.println(new PropertyEditorSupport("source2").getSource());
        try {
            new PropertyEditorSupport(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null source");
        }
    }
}
