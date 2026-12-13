'use strict';
function compatible(rules, slot, leftChoice, rightChoice) {
  return !rules.some(rule => rule.left === slot
    && rule.right === slot + 1
    && leftChoice.deleted.includes(rule.leftLetter)
    && rightChoice.deleted.includes(rule.rightLetter));
}
if (typeof module !== 'undefined' && module.exports) module.exports = { compatible };
if (typeof window !== 'undefined') window.WatadRules = { compatible };
