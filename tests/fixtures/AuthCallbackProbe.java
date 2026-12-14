import java.io.IOException;
import java.util.Arrays;
import java.util.Locale;
import javax.security.auth.callback.*;
import javax.security.sasl.*;

public class AuthCallbackProbe {
    private static void invalid(Runnable action) {
        try {
            action.run();
            throw new AssertionError("invalid callback accepted");
        } catch (IllegalArgumentException | UnsupportedOperationException e) {
            System.out.println(e.getClass().getSimpleName());
        }
    }
    public static void main(String[] args) throws Exception {
        NameCallback name = new NameCallback("name?", "suggestion");
        System.out.println(name.getPrompt() + " " + name.getDefaultName() + " " + name.getName());
        name.setName("user");
        System.out.println(name.getName());
        TextInputCallback input = new TextInputCallback("text");
        input.setText("answer");
        System.out.println(input.getDefaultText() + " " + input.getText());
        TextOutputCallback output = new TextOutputCallback(TextOutputCallback.WARNING, "attention");
        System.out.println(output.getMessageType() + " " + output.getMessage());
        LanguageCallback language = new LanguageCallback();
        language.setLocale(Locale.JAPAN);
        System.out.println(language.getLocale());
        PasswordCallback password = new PasswordCallback("pass", false);
        char[] dummy = {'a', 'b'};
        password.setPassword(dummy);
        dummy[0] = 'x';
        char[] copy = password.getPassword();
        copy[1] = 'y';
        System.out.println(!password.isEchoOn() && Arrays.equals(password.getPassword(), new char[]{'a', 'b'}));
        password.clearPassword();
        System.out.println(Arrays.equals(password.getPassword(), new char[]{' ', ' '}));
        password.setPassword(null);
        System.out.println(password.getPassword() == null);
        String[] choices = {"first", "second"};
        ChoiceCallback choice = new ChoiceCallback("select", choices, 1, true);
        choices[0] = "mutated";
        choice.getChoices()[1] = "mutated";
        System.out.println(Arrays.toString(choice.getChoices()) + " " + choice.allowMultipleSelections() + " " + choice.getDefaultChoice());
        int[] selections = {0, 1};
        choice.setSelectedIndexes(selections);
        selections[0] = 1;
        choice.getSelectedIndexes()[1] = 0;
        System.out.println(Arrays.toString(choice.getSelectedIndexes()));
        choice.setSelectedIndex(4);
        System.out.println(Arrays.toString(choice.getSelectedIndexes()));
        ConfirmationCallback prompt = new ConfirmationCallback("sure?", 1, new String[]{"red","blue"}, 1);
        prompt.getOptions()[0] = "changed";
        prompt.setSelectedIndex(7);
        System.out.println(prompt.getPrompt() + " " + prompt.getMessageType() + " " + prompt.getOptionType()
                + " " + prompt.getDefaultOption() + " " + prompt.getSelectedIndex() + " " + Arrays.toString(prompt.getOptions()));
        ConfirmationCallback plain = new ConfirmationCallback(2, 2, 3);
        System.out.println(plain.getPrompt() + " " + plain.getOptions() + " " + plain.getSelectedIndex());
        AuthorizeCallback auth = new AuthorizeCallback("id", "delegate");
        System.out.println(auth.getAuthenticationID() + " " + auth.getAuthorizationID() + " " + auth.getAuthorizedID());
        auth.setAuthorized(true);
        System.out.println(auth.getAuthorizedID());
        auth.setAuthorizedID("other");
        System.out.println(auth.getAuthorizedID());
        RealmChoiceCallback realms = new RealmChoiceCallback("realm", choices, 0, false);
        RealmCallback realm = new RealmCallback("domain", "realm");
        System.out.println(realms.getChoices()[0] + " " + realm.getDefaultText());
        UnsupportedCallbackException unsupported = new UnsupportedCallbackException(name, "unsupported");
        System.out.println((unsupported.getCallback() == name) + " " + unsupported.getMessage());
        AuthenticationException sasl = new AuthenticationException("failed", unsupported);
        System.out.println((sasl.getCause() == unsupported) + " " + sasl);
        SaslException nested = new SaslException();
        nested.initCause(new IOException("connection"));
        System.out.println(nested);
        invalid(() -> new NameCallback(""));
        invalid(() -> new PasswordCallback(null, true));
        invalid(() -> new ChoiceCallback("prompt", new String[]{"a",""}, 0, false));
        invalid(() -> new ConfirmationCallback(0, 2, 0));
        invalid(() -> new ConfirmationCallback(0, new String[]{"ok"}, 1));
        invalid(() -> new TextOutputCallback(3, "invalid"));
        invalid(() -> realms.setSelectedIndexes(new int[0]));
    }
}
