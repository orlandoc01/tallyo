export const RULE_SPLIT_SUBTITLE = 'A split rule divides each matching transaction into parts as it syncs.'
export const RULE_SPLIT_AMOUNT_RANGE_HINT = 'The amount range tests the transaction\'s full amount. Use it to keep fixed amounts away from transactions they don\'t fit, such as a bonus paycheck.'
export const RULE_SPLIT_TEMPLATE_HINT = 'A percent is a share of the transaction\'s amount, rounded to the cent. A fixed amount is exact: positive for spending, negative for refunds or credits. The last part takes the rest, so the parts always add up.'
export const RULE_SPLIT_RULE_LEVEL_HINT = 'Merchant name, tags and hide set here apply to every part. A part can use its own name, add tags, or be hidden by itself.'
export const RULE_SPLIT_NOT_RETROACTIVE = 'A split rule splits transactions as they sync, once they have posted. It does not change existing transactions; split those by hand.'
export const RULE_SPLIT_UNSPLIT_NOTE = 'With this amount fewer than two parts are above zero, so the rule would leave the transaction unsplit and send it to Review.'
export const REST_OF_AMOUNT = 'Rest of the amount'
export const ONLY_RULE_TAGS = 'Only the rule\'s tags'

export function partName(number: number | null) {
  return number === null ? 'the rest' : `part ${number}`
}
