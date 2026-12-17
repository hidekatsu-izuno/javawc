import java.beans.PropertyChangeEvent;
import java.beans.PropertyChangeListener;
import java.beans.PropertyEditor;
import java.beans.PropertyEditorManager;
import java.beans.PropertyEditorSupport;
import java.util.Arrays;

public class BeanEnumEditorProbe {
    enum Color {
        RED, GREEN {
            public String toString() { return "leaf"; }
        }
    }
    enum Empty {}
    public static final class Custom extends PropertyEditorSupport {}

    public static void main(String[] args) {
        PropertyEditorManager.setEditorSearchPath(new String[0]);
        PropertyEditor editor = PropertyEditorManager.findEditor(Color.class);
        System.out.println("initial=" + editor.getAsText() + "/" + editor.getJavaInitializationString());
        String[] tags = editor.getTags();
        tags[0] = "mutated";
        System.out.println(Arrays.toString(editor.getTags()));
        PropertyChangeListener listener = new PropertyChangeListener() {
            public void propertyChange(PropertyChangeEvent event) {
                if (event.getSource() != editor || event.getPropertyName() != null)
                    throw new AssertionError("event source");
                System.out.println("change=" + event.getOldValue() + "/" + event.getNewValue());
            }
        };
        editor.addPropertyChangeListener(listener);
        editor.setValue(null);
        editor.setAsText("GREEN");
        if (editor.getValue() != Color.GREEN) throw new AssertionError("constant");
        editor.setValue(Color.GREEN);
        System.out.println(editor.getAsText() + "/" + editor.getJavaInitializationString());
        try {
            editor.setValue("RED");
            throw new AssertionError("value type");
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
        try {
            editor.setAsText("leaf");
            throw new AssertionError("alias");
        } catch (IllegalArgumentException ex) {
            System.out.println("invalid name");
        }
        editor.setAsText("RED");
        editor.setAsText(null);
        editor.removePropertyChangeListener(listener);
        editor.setValue(Color.RED);
        System.out.println("empty=" + PropertyEditorManager.findEditor(Empty.class).getTags().length);
        PropertyEditorManager.registerEditor(Color.class, Custom.class);
        System.out.println("custom=" + (PropertyEditorManager.findEditor(Color.class) instanceof Custom));
        PropertyEditorManager.registerEditor(Color.class, null);
        System.out.println("reset=" + PropertyEditorManager.findEditor(Color.class).getTags().length);
    }
}
