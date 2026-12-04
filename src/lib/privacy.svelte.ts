class PrivacyMode {
  enabled = $state(false);

  path(value: string) {
    return this.enabled && value ? "Path hidden" : value;
  }

  text(value: string | null | undefined) {
    if (!value || !this.enabled) return value;
    const containsPath = /[a-z]:[\\/]|\\\\[^\\\s]+\\|(?:^|[\s("'=:])\/[\w.~@-]+(?:\/|\b)/i.test(value);
    const containsEmail = /[\w.!#$%&'*+/=?^\x60{|}~-]+@[\w.-]+\.[a-z]{2,}/i.test(value);
    return containsPath || containsEmail ? "Details hidden by Privacy Mode." : value;
  }
}

export const privacy = new PrivacyMode();
