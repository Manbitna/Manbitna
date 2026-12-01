package com.manbitna.app.students

import androidx.annotation.StringRes
import com.manbitna.api.students.Attention
import com.manbitna.api.students.ContactLanguage
import com.manbitna.api.students.ImportDateFormat
import com.manbitna.api.students.Relationship
import com.manbitna.api.students.Sex
import com.manbitna.api.students.StudentStatus
import com.manbitna.api.students.VerificationDocument
import com.manbitna.app.R

/** String-resource helpers for 002 domain enums (Arabic grammatical gender per FR-002). */
object StudentLabels {
    @StringRes
    fun status(status: StudentStatus, sex: Sex? = null): Int {
        val female = sex == Sex.Female
        return when (status) {
            StudentStatus.Applicant -> R.string.student_status_applicant
            StudentStatus.Enrolled -> if (female) R.string.student_status_enrolled_female else R.string.student_status_enrolled_male
            StudentStatus.Withdrawn -> if (female) R.string.student_status_withdrawn_female else R.string.student_status_withdrawn_male
            StudentStatus.Graduated -> if (female) R.string.student_status_graduated_female else R.string.student_status_graduated_male
        }
    }

    @StringRes
    fun relationship(rel: Relationship, sex: Sex? = null): Int = when (rel) {
        Relationship.Mother -> R.string.relationship_mother
        Relationship.Father -> R.string.relationship_father
        Relationship.Grandmother -> R.string.relationship_grandmother
        Relationship.Grandfather -> R.string.relationship_grandfather
        Relationship.Aunt -> R.string.relationship_aunt
        Relationship.Uncle -> R.string.relationship_uncle
        Relationship.Sibling -> R.string.relationship_sibling
        Relationship.LegalGuardian -> R.string.relationship_legal_guardian
        Relationship.Other -> R.string.relationship_other
        Relationship.Self -> if (sex == Sex.Female) R.string.relationship_self_female else R.string.relationship_self_male
    }

    @StringRes
    fun attention(a: Attention): Int = when (a) {
        Attention.NoGuardian -> R.string.attention_no_guardian
        Attention.NoPhone -> R.string.attention_no_phone
        Attention.UnverifiedPhone -> R.string.attention_unverified_phone
        Attention.UnverifiedLink -> R.string.attention_unverified_link
        Attention.NoPayer -> R.string.attention_no_payer
    }

    @StringRes
    fun sex(sex: Sex): Int = when (sex) {
        Sex.Male -> R.string.sex_male
        Sex.Female -> R.string.sex_female
    }

    @StringRes
    fun document(doc: VerificationDocument): Int = when (doc) {
        VerificationDocument.IdCard -> R.string.verification_document_id_card
        VerificationDocument.FamilyBooklet -> R.string.verification_document_family_booklet
    }

    @StringRes
    fun language(lang: ContactLanguage): Int = when (lang) {
        ContactLanguage.Ar -> R.string.contact_language_ar
        ContactLanguage.Fr -> R.string.contact_language_fr
        ContactLanguage.En -> R.string.contact_language_en
    }

    @StringRes
    fun dateFormat(fmt: ImportDateFormat): Int = when (fmt) {
        ImportDateFormat.Auto -> R.string.import_date_format_auto
        ImportDateFormat.Dmy -> R.string.import_date_format_dmy
        ImportDateFormat.Mdy -> R.string.import_date_format_mdy
        ImportDateFormat.Ymd -> R.string.import_date_format_ymd
    }
}
